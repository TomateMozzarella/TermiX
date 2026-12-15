use super::{remote_string, retry, SshTerminal};
use std::{
    io::{self, Read, Write},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

const EXTENSION: &[u8] = b"posix-rename@openssh.com";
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
    for field in [EXTENSION, source.as_bytes(), target.as_bytes()] {
        request.extend_from_slice(&(field.len() as u32).to_be_bytes());
        request.extend_from_slice(field);
    }

    let mut channel = retry(terminal, cancel, || terminal.ssh_session().channel_session())?;
    let result = (|| {
        retry(terminal, cancel, || channel.subsystem("sftp"))?;
        let deadline = Instant::now() + Duration::from_secs(10);
        write_packet(&mut channel, deadline, &[1, 0, 0, 0, 3])?; // SSH_FXP_INIT
        let version = read_packet(&mut channel, deadline)?;
        let Some(mut extensions) = version.strip_prefix(&[2, 0, 0, 0, 3]) else {
            return Err("sftp_unsupported".into());
        };
        let mut supported = false;
        while !extensions.is_empty() {
            let name = read_string(&mut extensions).ok_or("sftp_failed")?;
            let value = read_string(&mut extensions).ok_or("sftp_failed")?;
            supported |= name == EXTENSION && value == b"1";
        }
        if !supported {
            return Err("sftp_unsupported".into());
        }
        verify_target()?;
        if cancel.is_some_and(|cancel| cancel.load(Ordering::Acquire)) {
            return Err("sftp_cancelled".into());
        }

        // After sending the request, wait for the outcome even if cancelled.
        // Never retry with a different operation if the outcome is unknown.
        let deadline = Instant::now() + Duration::from_secs(10);
        write_packet(&mut channel, deadline, &request).map_err(|_| "sftp_replace_unconfirmed")?;
        let status = read_packet(&mut channel, deadline).map_err(|_| "sftp_replace_unconfirmed")?;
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
    })();
    let _ = terminal.finish_channel(&mut channel, Instant::now() + Duration::from_millis(250));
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

fn write_packet(channel: &mut ssh2::Channel, deadline: Instant, payload: &[u8]) -> Result<(), String> {
    let mut packet = Vec::with_capacity(4 + payload.len());
    packet.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    packet.extend_from_slice(payload);
    transfer(packet.len(), deadline, |offset| channel.write(&packet[offset..]))
}

fn read_packet(channel: &mut ssh2::Channel, deadline: Instant) -> Result<Vec<u8>, String> {
    let mut size = [0; 4];
    transfer(size.len(), deadline, |offset| channel.read(&mut size[offset..]))?;
    let size = u32::from_be_bytes(size) as usize;
    if size == 0 || size > MAX_PACKET {
        return Err("sftp_failed".into());
    }
    let mut packet = vec![0; size];
    transfer(size, deadline, |offset| channel.read(&mut packet[offset..]))?;
    Ok(packet)
}

fn transfer(len: usize, deadline: Instant, mut io: impl FnMut(usize) -> io::Result<usize>) -> Result<(), String> {
    let mut offset = 0;
    while offset < len {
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
