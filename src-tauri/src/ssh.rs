//! SSH uses libssh2 exclusively in Rust. Host verification precedes all
//! authentication. No remote command is assembled or passed to a local shell.
use crate::{models::AuthMethod, terminal::Output};
use base64::{engine::general_purpose::STANDARD_NO_PAD, Engine};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, VecDeque},
    io::{Read, Write},
    net::{Shutdown, TcpStream, ToSocketAddrs},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use zeroize::{Zeroize, Zeroizing};
mod folder_tracking;
pub mod maintenance;

const LIMIT: usize = 8;
const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_KNOWN_HOSTS_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Pin {
    key: String,
    algorithm: String,
    fingerprint: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Probe {
    pub ticket: String,
    pub host: String,
    pub port: u16,
    pub algorithm: String,
    pub fingerprint: String,
    pub previous_fingerprint: Option<String>,
    pub status: String,
}

struct Pending {
    session: ssh2::Session,
    socket: TcpStream,
    host: String,
    port: u16,
    pin: Pin,
    previous: Option<Pin>,
    expires: Instant,
}

// Deliberately no Debug/Serialize: auth material must not appear in errors/logs.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Auth {
    pub username: String,
    pub method: AuthMethod,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub key_path: String,
    #[serde(default)]
    pub passphrase: String,
    #[serde(default)]
    pub save_password: bool,
}
impl Drop for Auth {
    fn drop(&mut self) {
        self.password.zeroize();
        self.passphrase.zeroize();
    }
}

pub struct SshManager {
    pins_path: PathBuf,
    pending: Mutex<HashMap<String, Pending>>,
    sessions: Mutex<HashMap<String, Arc<SshTerminal>>>,
    opening: AtomicUsize,
    connecting: AtomicUsize,
    resolvers: Arc<AtomicUsize>,
}

struct Slot<'a>(&'a AtomicUsize);
impl Drop for Slot<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}
fn claim(count: &AtomicUsize) -> Result<Slot<'_>, String> {
    count
        .fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| {
            (n < LIMIT).then_some(n + 1)
        })
        .map_err(|_| "ssh_limit")?;
    Ok(Slot(count))
}

fn log_connection_time(phase: &str, started: Instant) {
    tracing::debug!(target: "termix::ssh_timing", phase, elapsed_ms = started.elapsed().as_millis() as u64);
}

fn endpoint(host: &str, port: u16) -> String {
    format!("[{host}]:{port}")
}
pub fn validate_endpoint(host: &str, port: u16) -> Result<String, String> {
    if host.chars().any(|c| c.is_control()) {
        return Err("invalid_host".into());
    }
    let host = host
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_ascii_lowercase();
    if host.is_empty()
        || host.len() > 253
        || port == 0
        || host.starts_with('-')
        || host
            .chars()
            .any(|c| !c.is_ascii_alphanumeric() && !".-:_".contains(c))
    {
        return Err("invalid_host".into());
    }
    Ok(host)
}
fn validate_username(value: &str) -> Result<(), String> {
    if value.is_empty() || value.len() > 256 || value.chars().any(|c| c.is_control()) {
        Err("invalid_username".into())
    } else {
        Ok(())
    }
}
fn size(cols: u16, rows: u16) -> Result<(), String> {
    if (2..=1000).contains(&cols) && (1..=500).contains(&rows) {
        Ok(())
    } else {
        Err("invalid_size".into())
    }
}

fn handshake(socket: &TcpStream) -> Result<(ssh2::Session, Pin), String> {
    socket
        .set_read_timeout(Some(TIMEOUT))
        .map_err(|_| "ssh_connect_failed")?;
    socket
        .set_write_timeout(Some(TIMEOUT))
        .map_err(|_| "ssh_connect_failed")?;
    let mut session = ssh2::Session::new().map_err(|_| "ssh_failed")?;
    use ssh2::MethodType;
    for (method, algorithms) in [
        (MethodType::Kex, "curve25519-sha256,curve25519-sha256@libssh.org,ecdh-sha2-nistp256,diffie-hellman-group-exchange-sha256,diffie-hellman-group14-sha256"),
        (MethodType::HostKey, "ssh-ed25519,ecdsa-sha2-nistp256,rsa-sha2-512,rsa-sha2-256"),
        (MethodType::SignAlgo, "ssh-ed25519,ecdsa-sha2-nistp256,rsa-sha2-512,rsa-sha2-256"),
        (MethodType::CryptCs, "chacha20-poly1305@openssh.com,aes256-gcm@openssh.com,aes128-gcm@openssh.com,aes256-ctr,aes128-ctr"),
        (MethodType::CryptSc, "chacha20-poly1305@openssh.com,aes256-gcm@openssh.com,aes128-gcm@openssh.com,aes256-ctr,aes128-ctr"),
        (MethodType::MacCs, "hmac-sha2-512-etm@openssh.com,hmac-sha2-256-etm@openssh.com,hmac-sha2-512,hmac-sha2-256"),
        (MethodType::MacSc, "hmac-sha2-512-etm@openssh.com,hmac-sha2-256-etm@openssh.com,hmac-sha2-512,hmac-sha2-256"),
    ] { session.method_pref(method, algorithms).map_err(|_| "ssh_handshake_failed")?; }
    session.set_timeout(10000);
    session.set_tcp_stream(socket.try_clone().map_err(|_| "ssh_failed")?);
    let handshake_started = Instant::now();
    session.handshake().map_err(|_| "ssh_handshake_failed")?;
    log_connection_time("handshake", handshake_started);
    let (key, algorithm) = session.host_key().ok_or("ssh_host_key_missing")?;
    let pin = Pin {
        key: STANDARD_NO_PAD.encode(key),
        algorithm: format!("{algorithm:?}"),
        fingerprint: format!("SHA256:{}", STANDARD_NO_PAD.encode(Sha256::digest(key))),
    };
    Ok((session, pin))
}

fn authenticate(session: &ssh2::Session, host: &str, port: u16, auth: &Auth) -> Result<Zeroizing<String>, String> {
    let authentication_started = Instant::now();
    let password = if auth.method == AuthMethod::Stored {
        crate::vault::read(host, port, &auth.username)?
    } else {
        Zeroizing::new(auth.password.clone())
    };
    match auth.method {
        AuthMethod::Password | AuthMethod::Stored => session
            .userauth_password(&auth.username, &password)
            .map_err(|_| "ssh_auth_failed")?,
        AuthMethod::Key => {
            let path = PathBuf::from(&auth.key_path);
            if !path.is_absolute() || !path.is_file() {
                return Err("ssh_key_invalid".into());
            }
            let pass = if auth.passphrase.is_empty() {
                None
            } else {
                Some(auth.passphrase.as_str())
            };
            session
                .userauth_pubkey_file(&auth.username, None, &path, pass)
                .map_err(|_| "ssh_auth_failed")?;
        }
        AuthMethod::Agent => {
            let mut agent = session.agent().map_err(|_| "ssh_agent_failed")?;
            agent.connect().map_err(|_| "ssh_agent_failed")?;
            agent.list_identities().map_err(|_| "ssh_agent_failed")?;
            let identities = agent.identities().map_err(|_| "ssh_agent_failed")?;
            let deadline = Instant::now() + TIMEOUT;
            for identity in identities.iter().take(16) {
                if Instant::now() >= deadline {
                    break;
                }
                if agent.userauth(&auth.username, identity).is_ok() {
                    break;
                }
            }
            let _ = agent.disconnect();
            if !session.authenticated() {
                return Err("ssh_agent_failed".into());
            }
        }
    }
    if !session.authenticated() {
        return Err("ssh_auth_failed".into());
    }
    log_connection_time("authentication", authentication_started);
    Ok(password)
}

impl SshManager {
    pub fn new(path: PathBuf) -> Self {
        Self {
            pins_path: path,
            pending: Mutex::new(HashMap::new()),
            sessions: Mutex::new(HashMap::new()),
            opening: AtomicUsize::new(0),
            connecting: AtomicUsize::new(0),
            resolvers: Arc::new(AtomicUsize::new(0)),
        }
    }
    fn lock_pins(&self) -> Result<std::fs::File, String> {
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.pins_path.with_extension("lock"))
            .map_err(|_| "known_hosts_failed")?;
        lock.lock().map_err(|_| "known_hosts_failed")?;
        Ok(lock)
    }

    fn reserve_session(&self) -> Result<Slot<'_>, String> {
        let sessions = self.sessions.lock().map_err(|_| "ssh_state")?;
        if sessions.len() + self.opening.load(Ordering::Acquire) >= LIMIT {
            return Err("ssh_limit".into());
        }
        claim(&self.opening)
    }

    fn pins(&self) -> Result<HashMap<String, Pin>, String> {
        match crate::atomic::read_bounded(&self.pins_path, MAX_KNOWN_HOSTS_BYTES) {
            Ok(bytes) => {
                serde_json::from_slice(&bytes).map_err(|_| "known_hosts_invalid".into())
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(HashMap::new()),
            Err(e) if e.kind() == std::io::ErrorKind::InvalidData => Err("known_hosts_invalid".into()),
            Err(_) => Err("known_hosts_failed".into()),
        }
    }
    pub fn probe(&self, host: &str, port: u16) -> Result<Probe, String> {
        let _slot = claim(&self.connecting)?;
        let host = validate_endpoint(host, port)?;
        {
            let mut p = self.pending.lock().map_err(|_| "ssh_state")?;
            p.retain(|_, v| {
                let keep = v.expires > Instant::now();
                if !keep {
                    let _ = v.socket.shutdown(Shutdown::Both);
                }
                keep
            });
            if p.len() >= LIMIT {
                return Err("ssh_limit".into());
            }
        }
        // DNS lookup is kept off the UI thread and bounded separately. The
        // resolver worker owns no credentials or sockets if it outlives timeout.
        let resolve_started = Instant::now();
        let name = host.clone();
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        self.resolvers
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| {
                (n < LIMIT).then_some(n + 1)
            })
            .map_err(|_| "ssh_limit")?;
        let resolvers = Arc::clone(&self.resolvers);
        std::thread::spawn(move || {
            let _slot = Slot(&resolvers);
            let result = (name.as_str(), port)
                .to_socket_addrs()
                .map(|a| a.take(8).collect::<Vec<_>>());
            let _ = tx.send(result);
        });
        let addresses = rx
            .recv_timeout(TIMEOUT)
            .map_err(|_| "ssh_timeout")?
            .map_err(|_| "ssh_resolve")?;
        let deadline = Instant::now() + TIMEOUT;
        log_connection_time("resolve", resolve_started);
        let connect_started = Instant::now();
        let mut connected = None;
        for address in addresses {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            if let Ok(socket) = TcpStream::connect_timeout(&address, remaining) {
                connected = Some(socket);
                break;
            }
        }
        let socket = connected.ok_or("ssh_connect_failed")?;
        log_connection_time("tcp", connect_started);
        let (session, pin) = handshake(&socket)?;
        let previous = self.pins()?.get(&endpoint(&host, port)).cloned();
        let status = match &previous {
            None => "unknown",
            Some(old) if *old == pin => "known",
            _ => "changed",
        };
        let ticket = uuid::Uuid::new_v4().to_string();
        let result = Probe {
            ticket: ticket.clone(),
            host: host.clone(),
            port,
            algorithm: pin.algorithm.clone(),
            fingerprint: pin.fingerprint.clone(),
            previous_fingerprint: previous.as_ref().map(|p| p.fingerprint.clone()),
            status: status.into(),
        };
        let mut pending = self.pending.lock().map_err(|_| "ssh_state")?;
        if pending.len() >= LIMIT {
            return Err("ssh_limit".into());
        }
        pending.insert(
            ticket,
            Pending {
                session,
                socket,
                host,
                port,
                pin,
                previous,
                expires: Instant::now() + Duration::from_secs(60),
            },
        );
        Ok(result)
    }
    pub fn cancel(&self, ticket: &str) {
        if let Ok(mut p) = self.pending.lock() {
            if let Some(v) = p.remove(ticket) {
                let _ = v.socket.shutdown(Shutdown::Both);
            }
        }
    }
    pub fn open(
        &self,
        ticket: &str,
        decision: &str,
        confirmation: &str,
        mut auth: Auth,
        cols: u16,
        rows: u16,
    ) -> Result<String, String> {
        let _slot = claim(&self.connecting)?;
        if auth.save_password && auth.method != AuthMethod::Password {
            return Err("vault_failed".into());
        }
        size(cols, rows)?;
        let connections = self.open_connection_guard()?;
        validate_username(&auth.username)?;
        if auth.password.len() > 4096 || auth.passphrase.len() > 4096 || auth.key_path.len() > 4096
        {
            return Err("ssh_auth_failed".into());
        }
        let pending = self
            .pending
            .lock()
            .map_err(|_| "ssh_state")?
            .remove(ticket)
            .ok_or("ssh_ticket_expired")?;
        if pending.expires <= Instant::now() {
            return Err("ssh_ticket_expired".into());
        }
        let reservation = self.reserve_session()?;
        {
            // Verify the persisted decision has not changed since this probe.
            let _lock = self.lock_pins()?;
            let mut pins = self.pins()?;
            if pins.get(&endpoint(&pending.host, pending.port)) != pending.previous.as_ref() {
                return Err("ssh_recheck_host".into());
            }
            let known = pending.previous.as_ref() == Some(&pending.pin);
            let allowed = if known {
                decision == "known"
            } else if pending.previous.is_none() {
                decision == "trust"
            } else {
                decision == "replace" && confirmation == pending.host
            };
            if !allowed {
                return Err("ssh_host_not_approved".into());
            }
            if !known {
                pins.insert(endpoint(&pending.host, pending.port), pending.pin.clone());
                let bytes = serde_json::to_vec_pretty(&pins).map_err(|_| "known_hosts_failed")?;
                if bytes.len() > MAX_KNOWN_HOSTS_BYTES {
                    return Err("known_hosts_failed".into());
                }
                crate::atomic::write(&self.pins_path, &bytes).map_err(|_| "known_hosts_failed")?;
            }
        }
        let session = pending.session;
        let password = authenticate(&session, &pending.host, pending.port, &auth)?;
        let report_folder = folder_tracking::available(&session);
        let shell_started = Instant::now();
        let mut channel = session
            .channel_session()
            .map_err(|_| "ssh_channel_failed")?;
        channel
            .request_pty(
                "xterm-256color",
                None,
                Some((cols as u32, rows as u32, 0, 0)),
            )
            .map_err(|_| "ssh_channel_failed")?;
        channel
            .handle_extended_data(ssh2::ExtendedData::Merge)
            .map_err(|_| "ssh_channel_failed")?;
        folder_tracking::start(&mut channel, report_folder).map_err(|_| "ssh_channel_failed")?;
        log_connection_time("shell", shell_started);
        if auth.save_password {
            if auth.method != AuthMethod::Password {
                return Err("vault_failed".into());
            }
            crate::vault::save(&pending.host, pending.port, &auth.username, &password)?;
            auth.method = AuthMethod::Stored;
        }
        if auth.method != AuthMethod::Password {
            auth.password.zeroize();
        }
        if auth.method != AuthMethod::Key {
            auth.passphrase.zeroize();
        }
        // libssh2 does not consume keepalive replies separately from other
        // global requests. Avoid stale SUCCESS/FAILURE packets being mistaken
        // for a later remote-forwarding response; normal I/O reports disconnects.
        session.set_keepalive(false, 15);
        session.set_blocking(false);
        let terminal = Arc::new(SshTerminal {
            _connections: connections,
            download_scope: format!(
                "{}:{}\0{}\0{}",
                pending.host, pending.port, auth.username, pending.pin.fingerprint
            ),
            forwarding: Mutex::new(Some(ForwardingAuth {
                host: pending.host,
                port: pending.port,
                pin: pending.pin,
                auth,
            })),
            socket: pending.socket,
            session,
            io: Mutex::new(SshIo {
                channel,
                input: VecDeque::new(),
                resize: None,
                exited: None,
            }),
            closed: AtomicBool::new(false),
            sftp_timed_out: AtomicBool::new(false),
            remote: crate::sftp::Remote::default(),
            documents: crate::document::Documents::default(),
            shell_started,
            first_output: AtomicBool::new(false),
        });
        let mut sessions = self.sessions.lock().map_err(|_| "ssh_state")?;
        let id = format!("ssh-{}", uuid::Uuid::new_v4());
        sessions.insert(id.clone(), terminal);
        drop(reservation);
        Ok(id)
    }
    pub fn get(&self, id: &str) -> Result<Arc<SshTerminal>, String> {
        self.sessions
            .lock()
            .map_err(|_| "ssh_state")?
            .get(id)
            .cloned()
            .ok_or("ssh_closed".into())
    }
    pub fn close(&self, id: &str) {
        if let Ok(mut sessions) = self.sessions.lock() {
            if let Some(session) = sessions.remove(id) {
                session.close();
            }
        }
    }
    pub fn has_file_operations(&self) -> bool {
        self.sessions.lock().map_or(true, |sessions|
            sessions.values().any(|session| crate::sftp::has_work(session)))
    }

    pub fn close_all(&self) {
        if let Ok(mut p) = self.pending.lock() {
            for (_, v) in p.drain() {
                let _ = v.socket.shutdown(Shutdown::Both);
            }
        }
        if let Ok(mut s) = self.sessions.lock() {
            for (_, v) in s.drain() {
                v.close();
            }
        }
    }
}
impl Drop for SshManager {
    fn drop(&mut self) {
        self.close_all();
    }
}

struct SshIo {
    channel: ssh2::Channel,
    input: VecDeque<Vec<u8>>,
    resize: Option<(u16, u16)>,
    exited: Option<Option<u32>>,
}
#[derive(Clone)]
struct ForwardingAuth {
    host: String,
    port: u16,
    pin: Pin,
    auth: Auth,
}

pub(crate) struct ForwardingTransport {
    pub(crate) session: ssh2::Session,
    socket: TcpStream,
    closed: AtomicBool,
}

impl ForwardingTransport {
    pub(crate) fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    pub(crate) fn close(&self) {
        self.closed.store(true, Ordering::Release);
        let _ = self.socket.shutdown(Shutdown::Both);
    }
}

impl Drop for ForwardingTransport {
    fn drop(&mut self) {
        self.close();
    }
}

pub struct SshTerminal {
    _connections: std::fs::File,
    forwarding: Mutex<Option<ForwardingAuth>>,
    pub(crate) download_scope: String,
    pub remote: crate::sftp::Remote,
    pub documents: crate::document::Documents,
    shell_started: Instant,
    first_output: AtomicBool,
    socket: TcpStream,
    session: ssh2::Session,
    io: Mutex<SshIo>,
    closed: AtomicBool,
    sftp_timed_out: AtomicBool,
}
impl SshTerminal {
    pub(crate) fn open_forwarding(&self) -> Result<ForwardingTransport, String> {
        let peer = self.socket.peer_addr().map_err(|_| "ssh_connect_failed")?;
        let socket = TcpStream::connect_timeout(&peer, TIMEOUT).map_err(|_| "ssh_connect_failed")?;
        let (session, pin) = handshake(&socket)?;
        // Recheck the new socket against the exact key already approved for this terminal.
        let forwarding = self.forwarding.lock().map_err(|_| "ssh_state")?
            .as_ref().filter(|_| !self.is_closed()).cloned().ok_or("tunnel_closed")?;
        if pin != forwarding.pin {
            return Err("ssh_recheck_host".into());
        }
        authenticate(&session, &forwarding.host, forwarding.port, &forwarding.auth)?;
        if self.is_closed() {
            return Err("tunnel_closed".into());
        }
        session.set_keepalive(false, 15);
        session.set_blocking(false);
        Ok(ForwardingTransport { session, socket, closed: AtomicBool::new(false) })
    }

    pub fn ssh_session(&self) -> &ssh2::Session {
        &self.session
    }
    /// Finish an established channel without closing the shared SSH transport.
    /// Returns false when a close acknowledgement is still pending.
    pub(crate) fn finish_channel(&self, channel: &mut ssh2::Channel, deadline: Instant) -> bool {
        while !self.is_closed() {
            match channel.close().and_then(|_| channel.wait_close()) {
                Err(error) if error.code() == ssh2::ErrorCode::Session(-37) => {
                    let remaining = deadline.saturating_duration_since(Instant::now());
                    if remaining.is_zero() {
                        return false;
                    }
                    std::thread::sleep(remaining.min(Duration::from_millis(10)));
                }
                _ => return true,
            }
        }
        true
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }
    pub fn write(&self, bytes: &[u8]) -> Result<(), String> {
        if self.closed.load(Ordering::Acquire) {
            return Err("ssh_closed".into());
        }
        let mut io = self.io.lock().map_err(|_| "ssh_state")?;
        if bytes.len() > 65536
            || io.input.iter().map(Vec::len).sum::<usize>() + bytes.len() > 262144
        {
            return Err("ssh_input_limit".into());
        }
        io.input.push_back(bytes.to_vec());
        Ok(())
    }
    pub fn resize(&self, cols: u16, rows: u16) -> Result<(), String> {
        size(cols, rows)?;
        self.io.lock().map_err(|_| "ssh_state")?.resize = Some((cols, rows));
        Ok(())
    }
    pub fn read(&self) -> Result<Output, String> {
        if self.closed.load(Ordering::Acquire) {
            if self.sftp_timed_out.load(Ordering::Acquire) {
                return Err("ssh_sftp_timeout".into());
            }
            return Ok(Output::Exit { code: None });
        }
        let mut io = self.io.lock().map_err(|_| "ssh_state")?;
        if let Some(code) = io.exited {
            return Ok(Output::Exit { code });
        }
        if let Some((cols, rows)) = io.resize {
            match io
                .channel
                .request_pty_size(cols as u32, rows as u32, None, None)
            {
                Ok(()) => io.resize = None,
                Err(e) if e.code() == ssh2::ErrorCode::Session(-37) => return Ok(Output::Pending),
                Err(_) => return Err("ssh_disconnected".into()),
            }
        }
        if let Some(mut bytes) = io.input.pop_front() {
            match io.channel.write(&bytes) {
                Ok(n) => {
                    if n < bytes.len() {
                        bytes.drain(..n);
                        io.input.push_front(bytes);
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => io.input.push_front(bytes),
                Err(_) => return Err("ssh_disconnected".into()),
            }
        }
        let mut packet = vec![0; 8193];
        packet[0] = crate::terminal::OUTPUT_DATA_TAG;
        match io.channel.read(&mut packet[1..]) {
            Ok(n) if n > 0 => {
                if !self.first_output.swap(true, Ordering::Relaxed) {
                    log_connection_time("first_output", self.shell_started);
                }
                packet.truncate(n + 1);
                Ok(Output::Data { packet })
            }
            Ok(_) if io.channel.eof() => {
                match io.channel.wait_close() {
                    Ok(()) => {}
                    Err(e) if e.code() == ssh2::ErrorCode::Session(-37) => {
                        return Ok(Output::Pending)
                    }
                    Err(_) => return Err("ssh_disconnected".into()),
                }
                let code = io
                    .channel
                    .exit_status()
                    .ok()
                    .and_then(|c| u32::try_from(c).ok());
                io.exited = Some(code);
                Ok(Output::Exit { code })
            }
            Ok(_) => Ok(Output::Pending),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                drop(io);
                if let Err(error) = self.session.keepalive_send() {
                    if error.code() != ssh2::ErrorCode::Session(-37) {
                        return Err("ssh_disconnected".into());
                    }
                }
                Ok(Output::Pending)
            }
            Err(_) => Err("ssh_disconnected".into()),
        }
    }
    pub fn close(&self) {
        self.closed.store(true, Ordering::Release);
        self.forwarding.lock().unwrap_or_else(|e| e.into_inner()).take();
        let _ = self.socket.shutdown(Shutdown::Both);
    }

    pub(crate) fn close_after_sftp_timeout(&self) {
        self.sftp_timed_out.store(true, Ordering::Release);
        self.close();
    }
}
impl Drop for SshTerminal {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests;
