use base64::{engine::general_purpose::STANDARD, Engine};
use russh::keys::PublicKeyOrCertificate;
use std::{
    error::Error,
    io::{BufRead, BufReader, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
const USER: &str = "transport-comparison";
const PASSWORD: &str = "termix-test-password";
const LIMIT: Duration = Duration::from_secs(8);

struct PinnedKey(russh::keys::PublicKey);

impl russh::client::Handler for PinnedKey {
    type Error = russh::Error;

    async fn check_server_key(&mut self, received: &PublicKeyOrCertificate) -> std::result::Result<bool, Self::Error> {
        Ok(received.certificate().is_none() && received.public_key().key_data() == self.0.key_data())
    }
}

fn connect_libssh2(address: SocketAddr, key: &[u8]) -> Result<ssh2::Session> {
    let tcp = TcpStream::connect_timeout(&address, LIMIT)?;
    tcp.set_read_timeout(Some(LIMIT))?;
    tcp.set_write_timeout(Some(LIMIT))?;
    let mut session = ssh2::Session::new()?;
    session.set_tcp_stream(tcp);
    session.set_timeout(LIMIT.as_millis() as u32);
    session.handshake()?;
    if session.host_key().map(|(key, _)| key) != Some(key) {
        return Err("Unexpected test host key".into());
    }
    session.userauth_password(USER, PASSWORD)?;
    Ok(session)
}

fn libssh2(address: SocketAddr, key: &[u8], echo_port: u16) -> Result<[Duration; 4]> {
    let start = Instant::now();
    let session = connect_libssh2(address, key)?;
    let connected = start.elapsed();
    let start = Instant::now();
    let mut shell = session.channel_session()?;
    shell.request_pty("xterm-256color", None, Some((80, 24, 0, 0)))?;
    shell.shell()?;
    let mut shell = BufReader::new(shell);
    let mut greeting = String::new();
    shell.read_line(&mut greeting)?;
    assert!(greeting.contains("SSH fixture ready"));
    let terminal = start.elapsed();
    let start = Instant::now();
    let sftp = session.sftp()?;
    assert!(!sftp.readdir(std::path::Path::new("/"))?.is_empty());
    let list = start.elapsed();
    let forwarder = connect_libssh2(address, key)?;
    let mut tunnel = forwarder.channel_direct_tcpip("127.0.0.1", echo_port, None)?;
    tunnel.write_all(b"echo")?;
    let start = Instant::now();
    shell.get_mut().write_all(b"overlap\r")?;
    let mut echo = String::new();
    shell.read_line(&mut echo)?;
    assert!(echo.contains("remote:overlap"));
    assert!(!sftp.readdir(std::path::Path::new("/"))?.is_empty());
    let overlap = start.elapsed();
    let mut reply = [0; 4];
    std::io::Read::read_exact(&mut tunnel, &mut reply)?;
    assert_eq!(&reply, b"echo");
    Ok([connected, terminal, list, overlap])
}

async fn russh(
    address: SocketAddr,
    key: russh::keys::PublicKey,
    echo_port: u16,
) -> Result<[Duration; 4]> {
    let start = Instant::now();
    let mut session = russh::client::connect(Arc::new(russh::client::Config::default()), address, PinnedKey(key)).await?;
    assert!(session.authenticate_password(USER, PASSWORD).await?.success());
    let connected = start.elapsed();
    let start = Instant::now();
    let shell = session.channel_open_session().await?;
    shell.request_pty(true, "xterm-256color", 80, 24, 0, 0, &[]).await?;
    shell.request_shell(true).await?;
    let mut shell = tokio::io::BufReader::new(shell.into_stream());
    let mut greeting = String::new();
    shell.read_line(&mut greeting).await?;
    assert!(greeting.contains("SSH fixture ready"));
    let terminal = start.elapsed();
    let start = Instant::now();
    let channel = session.channel_open_session().await?;
    channel.request_subsystem(true, "sftp").await?;
    let sftp = russh_sftp::client::SftpSession::new(channel.into_stream()).await?;
    assert!(sftp.read_dir("/").await?.next().is_some());
    let list = start.elapsed();
    let channel = session.channel_open_direct_tcpip("127.0.0.1", echo_port.into(), "127.0.0.1", 0).await?;
    let mut tunnel = channel.into_stream();
    tunnel.write_all(b"echo").await?;
    let start = Instant::now();
    shell.write_all(b"overlap\r").await?;
    let mut echo = String::new();
    shell.read_line(&mut echo).await?;
    assert!(echo.contains("remote:overlap"));
    assert!(sftp.read_dir("/").await?.next().is_some());
    let overlap = start.elapsed();
    let mut reply = [0; 4];
    tokio::io::AsyncReadExt::read_exact(&mut tunnel, &mut reply).await?;
    assert_eq!(&reply, b"echo");
    Ok([connected, terminal, list, overlap])
}

fn print_sample(transport: &str, sample: [Duration; 4]) {
    let micros = sample.map(|stage| stage.as_micros());
    println!("{transport},{},{},{},{}", micros[0], micros[1], micros[2], micros[3]);
}

#[tokio::main]
async fn main() -> Result<()> {
    let directory = std::env::var("TERMIX_SSH_TEST_DIR")?;
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, std::env::var("TERMIX_SSH_TEST_PORT")?.parse::<u16>()?));
    let public = std::fs::read_to_string(std::path::Path::new(&directory).join("host-key.pub"))?;
    let key = russh::keys::PublicKey::from_openssh(public.trim())?;
    let payload = STANDARD.decode(public.split_whitespace().nth(1).ok_or("Malformed fixture key")?)?;
    let echo = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let echo_port = echo.local_addr()?.port();
    std::thread::spawn(move || {
        for mut peer in echo.incoming().flatten() {
            std::thread::spawn(move || {
                if let Ok(mut writer) = peer.try_clone() {
                    let _ = std::io::copy(&mut peer, &mut writer);
                }
            });
        }
    });

    println!("transport,connect_auth_us,pty_first_output_us,sftp_list_us,shell_and_sftp_during_tunnel_us");
    for _ in 0..5 {
        let payload = payload.clone();
        let sample = tokio::task::spawn_blocking(move || libssh2(address, &payload, echo_port)).await??;
        print_sample("libssh2", sample);
        let sample = tokio::time::timeout(LIMIT, russh(address, key.clone(), echo_port)).await??;
        print_sample("russh", sample);
    }
    Ok(())
}
