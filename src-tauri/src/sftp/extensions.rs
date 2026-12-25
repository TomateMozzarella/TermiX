use super::{remote_string, retry, SshTerminal};
use std::{
    io::{self, Read, Write},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

const RENAME: &[u8] = b"posix-rename@openssh.com";
const ACCOUNTS: &[u8] = b"users-groups-by-id@openssh.com";
const MAX_PACKET: usize = 64 * 1024;

/// ssh2 exposes standard RENAME only. Use a short-lived SFTP v3 subsystem on
/// the authenticated transport for the OpenSSH extension request.
pub(super) fn replace(
    terminal: &SshTerminal,
    temporary: &Path,
    target: &Path,
    cancel: Option<&AtomicBool>,
    verify_target: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let source = remote_string(temporary)?;
    let target = remote_string(target)?;
    let mut request = vec![200]; // SSH_FXP_EXTENDED
    request.extend_from_slice(&1u32.to_be_bytes());
    for field in [RENAME, source.as_bytes(), target.as_bytes()] {
        request.extend_from_slice(&(field.len() as u32).to_be_bytes());
        request.extend_from_slice(field);
    }

    with_extension(terminal, cancel, RENAME, |channel| {
        verify_target()?;
        if cancel.is_some_and(|cancel| cancel.load(Ordering::Acquire)) {
            return Err("sftp_cancelled".into());
        }

        // After sending the request, wait for the outcome even if cancelled.
        // Never retry with a different operation if the outcome is unknown.
        let deadline = Instant::now() + Duration::from_secs(10);
        write_packet(terminal, channel, deadline, &request).map_err(|_| "sftp_replace_unconfirmed")?;
        let status = read_packet(terminal, channel, deadline).map_err(|_| "sftp_replace_unconfirmed")?;
        let mut body = status
            .strip_prefix(&[101, 0, 0, 0, 1])
            .ok_or("sftp_replace_unconfirmed")?;
        match read_u32(&mut body) {
            Some(0) => Ok(()),
            Some(2) => Err("sftp_missing".into()),
            Some(3) => Err("sftp_permission".into()),
            Some(8) => Err("sftp_unsupported".into()),
            Some(4) => Err("sftp_replace_refused".into()),
            Some(_) => Err("sftp_failed".into()),
            None => Err("sftp_replace_unconfirmed".into()),
        }
    })
}

pub(super) fn account_names(
    terminal: &SshTerminal,
    users: &[u32],
    groups: &[u32],
) -> Result<(Vec<Option<String>>, Vec<Option<String>>), String> {
    let mut request = vec![200, 0, 0, 0, 1];
    append_string(&mut request, ACCOUNTS);
    for ids in [users, groups] {
        let bytes: Vec<u8> = ids.iter().flat_map(|id| id.to_be_bytes()).collect();
        append_string(&mut request, &bytes);
    }
    with_extension(terminal, None, ACCOUNTS, |channel| {
        let deadline = Instant::now() + Duration::from_secs(3);
        write_packet(terminal, channel, deadline, &request)?;
        let reply = read_packet(terminal, channel, deadline)?;
        if let Some(mut status) = reply.strip_prefix(&[101, 0, 0, 0, 1]) {
            if read_u32(&mut status) == Some(8) {
                return Err("sftp_unsupported".into());
            }
        }
        let mut body = reply.strip_prefix(&[201, 0, 0, 0, 1]).ok_or("sftp_failed")?;
        let users = read_names(&mut body, users.len())?;
        let groups = read_names(&mut body, groups.len())?;
        if !body.is_empty() { return Err("sftp_failed".into()); }
        Ok((users, groups))
    })
}

fn append_string(packet: &mut Vec<u8>, value: &[u8]) {
    packet.extend_from_slice(&(value.len() as u32).to_be_bytes());
    packet.extend_from_slice(value);
}
fn read_names(body: &mut &[u8], count: usize) -> Result<Vec<Option<String>>, String> {
    let mut names = read_string(body).ok_or("sftp_failed")?;
    let mut result = Vec::with_capacity(count);
    for _ in 0..count {
        let bytes = read_string(&mut names).ok_or("sftp_failed")?;
        let name = std::str::from_utf8(bytes).ok().filter(|s| !s.is_empty() && s.len() <= 256 && !s.chars().any(char::is_control));
        result.push(name.map(str::to_owned));
    }
    if !names.is_empty() { return Err("sftp_failed".into()); }
    Ok(result)
}

fn with_extension<T>(
    terminal: &SshTerminal,
    cancel: Option<&AtomicBool>,
    extension: &[u8],
    operation: impl FnOnce(&mut ssh2::Channel) -> Result<T, String>,
) -> Result<T, String> {
    let mut pending = terminal.remote.extension_cleanup.lock().map_err(|_| "sftp_busy")?;
    if let Some(channel) = pending.as_mut() {
        if !terminal.finish_channel(channel, Instant::now() + Duration::from_millis(250)) {
            return Err("sftp_busy".into());
        }
        *pending = None;
    }
    // libssh2 keeps an unfinished channel open on the SSH session across EAGAIN.
    // Share the lock with the lazy browse subsystem until startup is resolved.
    let opening = terminal.remote.subsystem_open.lock().map_err(|_| "ssh_state")?;
    let mut channel = retry(terminal, cancel, || terminal.ssh_session().channel_session())?;
    let startup = retry(terminal, cancel, || channel.subsystem("sftp"));
    drop(opening);
    let result = (|| {
        startup?;
        let deadline = Instant::now() + Duration::from_secs(10);
        write_packet(terminal, &mut channel, deadline, &[1, 0, 0, 0, 3])?; // SSH_FXP_INIT
        let version = read_packet(terminal, &mut channel, deadline)?;
        let Some(mut extensions) = version.strip_prefix(&[2, 0, 0, 0, 3]) else {
            return Err("sftp_unsupported".into());
        };
        let mut supported = false;
        while !extensions.is_empty() {
            let name = read_string(&mut extensions).ok_or("sftp_failed")?;
            let value = read_string(&mut extensions).ok_or("sftp_failed")?;
            supported |= name == extension && value == b"1";
        }
        if !supported {
            return Err("sftp_unsupported".into());
        }
        operation(&mut channel)
    })();
    if !terminal.finish_channel(&mut channel, Instant::now() + Duration::from_millis(250)) {
        *pending = Some(channel);
    }
    result
}

fn read_u32(input: &mut &[u8]) -> Option<u32> {
    let (value, rest) = input.split_at_checked(4)?;
    *input = rest;
    Some(u32::from_be_bytes(value.try_into().ok()?))
}

fn read_string<'a>(input: &mut &'a [u8]) -> Option<&'a [u8]> {
    let len = read_u32(input)? as usize;
    let (value, rest) = input.split_at_checked(len)?;
    *input = rest;
    Some(value)
}

fn write_packet(terminal: &SshTerminal, channel: &mut ssh2::Channel, deadline: Instant, payload: &[u8]) -> Result<(), String> {
    let mut packet = Vec::with_capacity(4 + payload.len());
    packet.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    packet.extend_from_slice(payload);
    transfer(terminal, packet.len(), deadline, |offset| channel.write(&packet[offset..]))
}

fn read_packet(terminal: &SshTerminal, channel: &mut ssh2::Channel, deadline: Instant) -> Result<Vec<u8>, String> {
    let mut size = [0; 4];
    transfer(terminal, size.len(), deadline, |offset| channel.read(&mut size[offset..]))?;
    let size = u32::from_be_bytes(size) as usize;
    if size == 0 || size > MAX_PACKET {
        return Err("sftp_failed".into());
    }
    let mut packet = vec![0; size];
    transfer(terminal, size, deadline, |offset| channel.read(&mut packet[offset..]))?;
    Ok(packet)
}

fn transfer(terminal: &SshTerminal, len: usize, deadline: Instant, mut io: impl FnMut(usize) -> io::Result<usize>) -> Result<(), String> {
    let mut offset = 0;
    while offset < len {
        if terminal.is_closed() { return Err("ssh_closed".into()); }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err("sftp_timeout".into());
        }
        match io(offset) {
            Ok(0) => return Err("sftp_failed".into()),
            Ok(count) => offset += count,
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(remaining.min(Duration::from_millis(10)));
            }
            Err(_) => return Err("sftp_failed".into()),
        }
    }
    Ok(())
}
