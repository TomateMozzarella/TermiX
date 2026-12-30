use tauri::State;
use crate::{error::AppError, terminal::{Output, ShellProfile, TerminalManager}};

#[derive(serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Transport {
    Local,
    Ssh,
}

#[tauri::command]
pub fn terminal_profiles() -> Vec<ShellProfile> {
    crate::terminal::profiles()
}

// Blocking PTY operations run on the blocking pool, never the UI thread.

#[tauri::command]
pub async fn open_terminal(
    profile: String,
    cols: u16,
    rows: u16,
    app: tauri::AppHandle,
) -> Result<String, AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Manager;
        app.state::<TerminalManager>().open(&profile, cols, rows)
    })
    .await
    .map_err(|_| "PTY startup worker failed")?.map_err(AppError::from)
}

#[tauri::command]
pub async fn read_terminal(
    ssh: State<'_, crate::ssh::SshManager>,
    state: State<'_, TerminalManager>,
    id: String,
    transport: Transport,
) -> Result<tauri::ipc::Response, AppError> {
    let output = match transport {
        Transport::Ssh => {
            let session = ssh.get(&id)?;
            let output = tauri::async_runtime::spawn_blocking(move || session.read())
                .await
                .map_err(|_| "ssh_failed")??;
            if matches!(output, Output::Pending) {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            output
        }
        Transport::Local => {
            let session = state.get(&id)?;
            tauri::async_runtime::spawn_blocking(move || session.read())
                .await
                .map_err(|_| "PTY read worker failed")??
        }
    };
    Ok(tauri::ipc::Response::new(encode_output(output)))
}

// A one-byte discriminator, followed by raw data, an optional little-endian
// exit code, or a UTF-8 error. Pull only after xterm has parsed the previous
// response, retaining the existing bounded queue and backpressure.
fn encode_output(output: Output) -> Vec<u8> {
    match output {
        Output::Pending => vec![0],
        Output::Data { packet } => packet,
        Output::Exit { code } => {
            let mut packet = vec![2];
            if let Some(code) = code {
                packet.extend_from_slice(&code.to_le_bytes());
            }
            packet
        }
        Output::Error { message } => {
            let mut packet = Vec::with_capacity(message.len() + 1);
            packet.push(3);
            packet.extend_from_slice(message.as_bytes());
            packet
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::ipc::{Channel, InvokeResponseBody};
    use tokio::sync::mpsc;

    #[test]
    fn binary_output_preserves_bytes_and_status() {
        assert_eq!(encode_output(Output::Pending), vec![0]);
        assert_eq!(encode_output(Output::Data {packet: vec![1, 0, 255, 0xe2, 0x82]}), vec![1, 0, 255, 0xe2, 0x82]);
        assert_eq!(encode_output(Output::Exit { code: None }), vec![2]);
        assert_eq!(encode_output(Output::Exit {code: Some(0x12345678)}), vec![2, 0x78, 0x56, 0x34, 0x12]);
        assert_eq!(encode_output(Output::Error {message: "SSH failed".into()}), b"\x03SSH failed");
    }

    #[tokio::test]
    async fn binary_push_prototype_waits_for_the_consumer_and_stops_when_it_detaches() {
        let (output_tx, mut output_rx) = mpsc::channel(1);
        let (ack_tx, mut ack_rx) = mpsc::channel(1);
        let channel = Channel::<InvokeResponseBody>::new(move |message| {
            output_tx.try_send(message).map_err(|error| {
                tauri::Error::Io(std::io::Error::other(error.to_string()))
            })
        });
        let packets = [vec![1, 0, 0xe2, 0x82], vec![1, 0xac, 255], vec![2]];
        let producer = tokio::spawn(async move {
            for packet in packets {
                channel.send(InvokeResponseBody::Raw(packet)).unwrap();
                if ack_rx.recv().await.is_none() {
                    return;
                }
            }
        });
        assert!(matches!(output_rx.recv().await, Some(InvokeResponseBody::Raw(bytes)) if bytes == [1, 0, 0xe2, 0x82]));
        assert!(matches!(output_rx.try_recv(), Err(mpsc::error::TryRecvError::Empty)));
        ack_tx.send(()).await.unwrap();
        assert!(matches!(output_rx.recv().await, Some(InvokeResponseBody::Raw(bytes)) if bytes == [1, 0xac, 255]));
        // A detached consumer releases its acknowledgement sender. Output
        // remains bounded and the old producer exits without sending more.
        drop(ack_tx);
        tokio::time::timeout(std::time::Duration::from_secs(1), producer)
            .await
            .unwrap()
            .unwrap();
        assert!(output_rx.recv().await.is_none());
    }
}

#[tauri::command]
pub async fn write_terminal(
    ssh: State<'_, crate::ssh::SshManager>,
    state: State<'_, TerminalManager>,
    id: String,
    transport: Transport,
    data: Vec<u8>,
) -> Result<(), AppError> {
    match transport {
        Transport::Ssh => ssh.get(&id)?.write(&data).map_err(AppError::from),
        Transport::Local => {
            let session = state.get(&id)?;
            tauri::async_runtime::spawn_blocking(move || session.write(&data))
                .await
                .map_err(|_| "PTY write worker failed")?
                .map_err(AppError::from)
        }
    }
}

#[tauri::command]
pub async fn resize_terminal(
    ssh: State<'_, crate::ssh::SshManager>,
    state: State<'_, TerminalManager>,
    id: String,
    transport: Transport,
    cols: u16,
    rows: u16,
) -> Result<(), AppError> {
    match transport {
        Transport::Ssh => ssh.get(&id)?.resize(cols, rows).map_err(AppError::from),
        Transport::Local => {
            let session = state.get(&id)?;
            tauri::async_runtime::spawn_blocking(move || session.resize(cols, rows))
                .await
                .map_err(|_| "PTY resize worker failed")?
                .map_err(AppError::from)
        }
    }
}

#[tauri::command]
pub async fn close_terminal(
    app: tauri::AppHandle,
    id: String,
    transport: Transport,
) -> Result<(), AppError> {
    use tauri::Manager;
    match transport {
        Transport::Ssh => {
            app.state::<crate::ssh::SshManager>().close(&id);
            Ok(())
        }
        Transport::Local => {
            tauri::async_runtime::spawn_blocking(move || app.state::<TerminalManager>().close(&id))
                .await
                .map_err(|_| "PTY close worker failed")?
                .map_err(AppError::from)
        }
    }
}
