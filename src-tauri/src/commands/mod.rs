use crate::terminal::{Output, ShellProfile, TerminalManager};
use crate::{error::AppError, models::Session, AppState};
use tauri::State;

#[tauri::command]
pub fn take_launch_session(state: State<'_, AppState>) -> Result<Option<Session>, String> {
    let Some(id) = state
        .launch_session
        .lock()
        .map_err(|_| "session_missing")?
        .take()
    else {
        return Ok(None);
    };
    state
        .sessions
        .lock()
        .map_err(|_| "session_missing")?
        .catalog()
        .sessions
        .into_iter()
        .find(|session| session.id == id)
        .map(Some)
        .ok_or_else(|| "session_missing".into())
}

#[tauri::command]
pub async fn create_session_shortcut(app: tauri::AppHandle, id: String) -> Result<(), String> {
    use tauri::Manager;
    let session = app
        .state::<AppState>()
        .sessions
        .lock()
        .map_err(|_| "session_missing")?
        .catalog()
        .sessions
        .into_iter()
        .find(|session| session.id == id && session.kind != crate::models::SessionKind::Serial)
        .ok_or("session_missing")?;
    tauri::async_runtime::spawn_blocking(move || {
        crate::shortcut::create(&session.id, &session.name)
    })
    .await
    .map_err(|_| "shortcut_failed")?
}

#[tauri::command]
pub async fn ping_session(
    app: tauri::AppHandle,
    id: String,
) -> Result<crate::ping::PingResult, String> {
    use tauri::Manager;
    let session = app
        .state::<AppState>()
        .sessions
        .lock()
        .map_err(|_| "session_missing")?
        .catalog()
        .sessions
        .into_iter()
        .find(|session| {
            session.id == id
                && matches!(
                    session.kind,
                    crate::models::SessionKind::Ssh | crate::models::SessionKind::Rdp
                )
        })
        .ok_or("session_missing")?;
    let endpoint = crate::address::normalize(&session.host, session.port)?;
    tauri::async_runtime::spawn_blocking(move || crate::ping::probe(&endpoint.host))
        .await
        .map_err(|_| "ping_failed")?
}

#[tauri::command]
pub fn open_rdp_session(state: State<'_, AppState>, id: String) -> Result<(), String> {
    #[cfg(not(windows))]
    {
        let _ = (state, id);
        Err("rdp_unavailable".into())
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt;
        use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;

        let session = state
            .sessions
            .lock()
            .map_err(|_| "session_missing")?
            .catalog()
            .sessions
            .into_iter()
            .find(|session| session.id == id && session.kind == crate::models::SessionKind::Rdp)
            .ok_or("session_missing")?;
        let endpoint = crate::address::normalize(&session.host, session.port)?;
        let destination = if endpoint.host.contains(':') {
            format!("[{}]:{}", endpoint.host, endpoint.port)
        } else {
            format!("{}:{}", endpoint.host, endpoint.port)
        };
        let mut buffer = [0u16; 1024];
        // SAFETY: buffer is writable for the number of UTF-16 units supplied.
        let length =
            unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
        if length == 0 || length >= buffer.len() {
            return Err("rdp_launch".into());
        }
        let executable = std::path::PathBuf::from(std::ffi::OsString::from_wide(&buffer[..length]))
            .join("mstsc.exe");
        let mut child = std::process::Command::new(executable)
            .arg(format!("/v:{destination}"))
            .spawn()
            .map_err(|_| "rdp_launch")?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

#[tauri::command]
pub fn get_preferences(
    state: State<'_, AppState>,
) -> Result<Option<crate::preferences::Preferences>, String> {
    state
        .preferences
        .lock()
        .map_err(|_| "preferences_read_failed")?
        .read()
}

#[tauri::command]
pub async fn editor_terminal_output(app: tauri::AppHandle, text: String) -> Result<(), String> {
    use tauri::Manager;
    let preferences = app
        .state::<AppState>()
        .preferences
        .lock()
        .map_err(|_| "preferences_invalid")?
        .read()?
        .ok_or("preferences_invalid")?;
    if preferences.editor == "integrated" || preferences.editor_path.is_empty() {
        return Err("invalid_editor".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<crate::document::OutputCopies>()
            .open(&preferences.editor_path, &text)
    })
    .await
    .map_err(|_| "editor_launch".to_owned())?
}

#[tauri::command]
pub fn save_preferences(
    state: State<'_, AppState>,
    preferences: crate::preferences::Preferences,
) -> Result<crate::preferences::Preferences, String> {
    state
        .preferences
        .lock()
        .map_err(|_| "preferences_save_failed")?
        .save(preferences)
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
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Manager;
        app.state::<TerminalManager>().open(&profile, cols, rows)
    })
    .await
    .map_err(|_| "PTY startup worker failed".to_string())?
}

#[tauri::command]
pub async fn read_terminal(
    ssh: State<'_, crate::ssh::SshManager>,
    state: State<'_, TerminalManager>,
    id: String,
) -> Result<Output, String> {
    if id.starts_with("ssh-") {
        let session = ssh.get(&id)?;
        return tauri::async_runtime::spawn_blocking(move || session.read())
            .await
            .map_err(|_| "ssh_failed".to_string())?;
    }
    let session = state.get(&id)?;
    tauri::async_runtime::spawn_blocking(move || session.read())
        .await
        .map_err(|_| "PTY read worker failed".to_string())?
}

#[tauri::command]
pub async fn write_terminal(
    ssh: State<'_, crate::ssh::SshManager>,
    state: State<'_, TerminalManager>,
    id: String,
    data: Vec<u8>,
) -> Result<(), String> {
    if id.starts_with("ssh-") {
        return ssh.get(&id)?.write(&data);
    }
    let session = state.get(&id)?;
    tauri::async_runtime::spawn_blocking(move || session.write(&data))
        .await
        .map_err(|_| "PTY write worker failed".to_string())?
}

#[tauri::command]
pub async fn resize_terminal(
    ssh: State<'_, crate::ssh::SshManager>,
    state: State<'_, TerminalManager>,
    id: String,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    if id.starts_with("ssh-") {
        return ssh.get(&id)?.resize(cols, rows);
    }
    let session = state.get(&id)?;
    tauri::async_runtime::spawn_blocking(move || session.resize(cols, rows))
        .await
        .map_err(|_| "PTY resize worker failed".to_string())?
}

#[tauri::command]
pub async fn close_terminal(app: tauri::AppHandle, id: String) -> Result<(), String> {
    if id.starts_with("ssh-") {
        use tauri::Manager;
        app.state::<crate::ssh::SshManager>().close(&id);
        return Ok(());
    }
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Manager;
        app.state::<TerminalManager>().close(&id)
    })
    .await
    .map_err(|_| "PTY close worker failed".to_string())?
}

#[tauri::command]
pub async fn ssh_probe(
    app: tauri::AppHandle,
    host: String,
    port: u16,
) -> Result<crate::ssh::Probe, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Manager;
        app.state::<crate::ssh::SshManager>().probe(&host, port)
    })
    .await
    .map_err(|_| "ssh_failed".to_string())?
}
#[tauri::command]
pub fn ssh_cancel(state: State<'_, crate::ssh::SshManager>, ticket: String) {
    state.cancel(&ticket);
}
#[tauri::command]
pub async fn ssh_open(
    app: tauri::AppHandle,
    ticket: String,
    decision: String,
    confirmation: String,
    auth: crate::ssh::Auth,
    cols: u16,
    rows: u16,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Manager;
        app.state::<crate::ssh::SshManager>().open(
            &ticket,
            &decision,
            &confirmation,
            auth,
            cols,
            rows,
        )
    })
    .await
    .map_err(|_| "ssh_failed".to_string())?
}
#[tauri::command]
pub async fn ssh_forget_password(host: String, port: u16, username: String) -> Result<(), String> {
    let host = crate::ssh::validate_endpoint(&host, port)?;
    tauri::async_runtime::spawn_blocking(move || crate::vault::delete(&host, port, &username))
        .await
        .map_err(|_| "vault_failed".to_string())?
}

#[tauri::command]
pub fn list_sessions(state: State<'_, AppState>) -> Result<Vec<Session>, AppError> {
    let store = state.sessions.lock().map_err(|_| AppError::LockPoisoned)?;
    Ok(store.all())
}

#[tauri::command]
pub fn save_session(state: State<'_, AppState>, session: Session) -> Result<Session, AppError> {
    let mut store = state.sessions.lock().map_err(|_| AppError::LockPoisoned)?;
    store.upsert(session)
}

#[tauri::command]
pub fn delete_session(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let mut store = state.sessions.lock().map_err(|_| AppError::LockPoisoned)?;
    store.delete(&id)
}

#[tauri::command]
pub fn get_catalog(state: State<'_, AppState>) -> Result<crate::models::Catalog, AppError> {
    Ok(state
        .sessions
        .lock()
        .map_err(|_| AppError::LockPoisoned)?
        .catalog())
}
#[tauri::command]
pub fn reload_catalog(state: State<'_, AppState>) -> Result<crate::models::Catalog, AppError> {
    state
        .sessions
        .lock()
        .map_err(|_| AppError::LockPoisoned)?
        .reload()
}
#[tauri::command]
pub fn save_folder(
    state: State<'_, AppState>,
    folder: crate::models::Folder,
) -> Result<crate::models::Catalog, AppError> {
    state
        .sessions
        .lock()
        .map_err(|_| AppError::LockPoisoned)?
        .save_folder(folder)
}
#[tauri::command]
pub fn delete_folder(
    state: State<'_, AppState>,
    id: String,
) -> Result<crate::models::Catalog, AppError> {
    state
        .sessions
        .lock()
        .map_err(|_| AppError::LockPoisoned)?
        .delete_folder(&id)
}
#[tauri::command]
pub fn touch_session(
    state: State<'_, AppState>,
    id: String,
) -> Result<crate::models::Catalog, AppError> {
    state
        .sessions
        .lock()
        .map_err(|_| AppError::LockPoisoned)?
        .touch(&id)
}
#[tauri::command]
pub async fn pick_session_import(
    window: tauri::WebviewWindow,
) -> Result<Option<crate::models::Catalog>, String> {
    let Some(path) = crate::files::choose(window, crate::files::Choice::Import).await? else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || {
        crate::storage::SessionStore::read_import(&path)
            .map(Some)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|_| "session_import_failed".to_string())?
}
#[tauri::command]
pub fn import_sessions(
    state: State<'_, AppState>,
    catalog: crate::models::Catalog,
) -> Result<crate::models::Catalog, AppError> {
    state
        .sessions
        .lock()
        .map_err(|_| AppError::LockPoisoned)?
        .import(catalog)
}
#[tauri::command]
pub async fn export_sessions(
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
    session_id: Option<String>,
    folder_id: Option<String>,
) -> Result<bool, String> {
    let bytes = {
        let store = state.sessions.lock().map_err(|_| "session_save_failed")?;
        if session_id.is_some() || folder_id.is_some() {
            let mut catalog = store.catalog();
            if let Some(folder) = folder_id.as_deref() {
                catalog.sessions.retain(|session| session.group == folder);
            }
            if let Some(session) = session_id.as_deref() {
                catalog.sessions.retain(|item| item.id == session);
                catalog.folders.retain(|folder| {
                    catalog
                        .sessions
                        .iter()
                        .any(|session| session.group == folder.id)
                });
            } else if let Some(folder) = folder_id.as_deref() {
                catalog.folders.retain(|item| item.id == folder);
            }
            serde_json::to_vec_pretty(&catalog).map_err(|_| "session_export_failed")?
        } else {
            store.export().map_err(|e| e.to_string())?
        }
    };
    let Some(path) = crate::files::choose(window, crate::files::Choice::Export).await? else {
        return Ok(false);
    };
    tauri::async_runtime::spawn_blocking(move || {
        crate::atomic::write(&path, &bytes)
            .map(|_| true)
            .map_err(|_| "session_export_failed".into())
    })
    .await
    .map_err(|_| "session_export_failed".to_string())?
}
#[tauri::command]
pub async fn choose_editor(window: tauri::WebviewWindow) -> Result<Option<String>, String> {
    let Some(path) = crate::files::choose(window, crate::files::Choice::Editor).await? else {
        return Ok(None);
    };
    let path = path.to_string_lossy().to_string();
    crate::editors::validate_path(&path, true)?;
    Ok(Some(path))
}
#[tauri::command]
pub async fn detect_editor(editor: String) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || crate::editors::detect(&editor))
        .await
        .map_err(|_| "invalid_editor".to_string())?
}
#[tauri::command]
pub async fn sftp_local_open(
    state: State<'_, crate::ssh::SshManager>,
    window: tauri::WebviewWindow,
    id: String,
) -> Result<Option<crate::local_files::Listing>, String> {
    let terminal = state.get(&id)?;
    let Some(path) = crate::files::choose(window, crate::files::Choice::UploadFolder).await? else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || {
        if terminal.is_closed() {
            return Err("ssh_closed".into());
        }
        let (browser, listing) = crate::local_files::Browser::open(path)?;
        *terminal
            .remote
            .local_browser
            .lock()
            .map_err(|_| "sftp_local")? = Some(browser);
        Ok(Some(listing))
    })
    .await
    .map_err(|_| "sftp_local".to_owned())?
}

#[tauri::command]
pub async fn sftp_local_list(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    token: Option<String>,
    up: bool,
    path: Option<String>,
) -> Result<crate::local_files::Listing, String> {
    let terminal = state.get(&id)?;
    tauri::async_runtime::spawn_blocking(move || {
        if terminal.is_closed() {
            return Err("ssh_closed".into());
        }
        terminal
            .remote
            .local_browser
            .lock()
            .map_err(|_| "sftp_local")?
            .as_mut()
            .ok_or("sftp_local")?
            .navigate(
                token.as_deref(),
                up,
                path.as_deref().map(std::path::Path::new),
            )
    })
    .await
    .map_err(|_| "sftp_local".to_owned())?
}

#[tauri::command]
pub async fn sftp_local_upload(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    token: String,
    directory: String,
    overwrite: bool,
    conflict_policy: Option<String>,
    folder: Option<bool>,
) -> Result<String, String> {
    let terminal = state.get(&id)?;
    let remote = crate::sftp::path(&directory)?;
    let policy = crate::sftp::UploadConflictPolicy::parse(conflict_policy.as_deref())?;
    tauri::async_runtime::spawn_blocking(move || {
        if terminal.is_closed() {
            return Err("ssh_closed".into());
        }
        if folder.unwrap_or(false) {
            let local = terminal
                .remote
                .local_browser
                .lock()
                .map_err(|_| "sftp_local")?
                .as_ref()
                .ok_or("sftp_local")?
                .upload_folder(&token)?;
            return crate::sftp::start_managed_folder(terminal, directory, local, overwrite, true, policy);
        }
        let (name, file) = terminal
            .remote
            .local_browser
            .lock()
            .map_err(|_| "sftp_local")?
            .as_ref()
            .ok_or("sftp_local")?
            .upload_file(&token)?;
        let destination = remote.join(name);
        let destination = destination.to_str().ok_or("sftp_path")?.replace('\\', "/");
        crate::sftp::start_local_upload(terminal, destination, file, overwrite, policy)
    })
    .await
    .map_err(|_| "sftp_local".to_owned())?
}

#[tauri::command]
pub async fn sftp_dropped_upload(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    directory: String,
    name: String,
    encoded: String,
    overwrite: bool,
    conflict_policy: Option<String>,
) -> Result<String, String> {
    use base64::Engine;
    let policy = crate::sftp::UploadConflictPolicy::parse(conflict_policy.as_deref())?;
    const LIMIT: usize = 8 * 1024 * 1024;
    if encoded.len() > LIMIT.div_ceil(3) * 4 {
        return Err("sftp_drop_size".into());
    }
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.len() > 255
        || name.contains(['/', '\\', ':'])
        || name.chars().any(char::is_control)
    {
        return Err("sftp_path".into());
    }
    let terminal = state.get(&id)?;
    let destination = crate::sftp::path(&directory)?.join(name);
    let destination = destination.to_str().ok_or("sftp_path")?.replace('\\', "/");
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .map_err(|_| "sftp_local")?;
        if bytes.len() > LIMIT {
            return Err("sftp_drop_size".into());
        }
        crate::sftp::start_dropped_upload(terminal, destination, bytes, overwrite, policy)
    })
    .await
    .map_err(|_| "sftp_local".to_owned())?
}

#[tauri::command]
pub async fn sftp_list(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    path: String,
    details: Option<bool>,
) -> Result<crate::sftp::Listing, String> {
    let terminal = state.get(&id)?;
    tauri::async_runtime::spawn_blocking(move || crate::sftp::list_with_details(&terminal, &path, details.unwrap_or(false)))
        .await
        .map_err(|_| "sftp_failed".to_owned())?
}
#[tauri::command]
pub fn sftp_progress(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
) -> Result<Option<crate::sftp::Progress>, String> {
    let terminal = state.get(&id)?;
    crate::sftp::progress(&terminal)
}
#[tauri::command]
pub fn sftp_pause_transfer(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    transfer: String,
    paused: bool,
) -> Result<(), String> {
    let terminal = state.get(&id)?;
    crate::sftp::set_transfer_paused(&terminal, &transfer, paused)
}

#[tauri::command]
pub fn sftp_resolve_upload_conflict(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    transfer: String,
    conflict: String,
    replace: bool,
) -> Result<(), String> {
    let terminal = state.get(&id)?;
    crate::sftp::resolve_upload_conflict(&terminal, &transfer, &conflict, replace)
}

#[tauri::command]
pub fn sftp_cancel(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    transfer: String,
) -> Result<(), String> {
    let terminal = state.get(&id)?;
    crate::sftp::cancel(&terminal, &transfer);
    Ok(())
}
#[tauri::command]
pub async fn sftp_upload(
    state: State<'_, crate::ssh::SshManager>,
    window: tauri::WebviewWindow,
    id: String,
    directory: String,
    overwrite: bool,
    conflict_policy: Option<String>,
) -> Result<Option<String>, String> {
    let policy = crate::sftp::UploadConflictPolicy::parse(conflict_policy.as_deref())?;
    let terminal = state.get(&id)?;
    let remote = crate::sftp::path(&directory)?;
    let Some(local) = crate::files::choose(window, crate::files::Choice::Upload).await? else {
        return Ok(None);
    };
    let name = local
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("sftp_path")?;
    let destination = remote
        .join(name)
        .to_str()
        .ok_or("sftp_path")?
        .replace('\\', "/");
    crate::sftp::start_upload(terminal, destination, local, overwrite, policy).map(Some)
}
#[tauri::command]
pub async fn sftp_download(
    state: State<'_, crate::ssh::SshManager>,
    window: tauri::WebviewWindow,
    id: String,
    path: String,
    use_local_folder: Option<bool>,
) -> Result<Option<String>, String> {
    let terminal = state.get(&id)?;
    let remote = crate::sftp::path(&path)?;
    let name = remote
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("sftp_path")?
        .to_owned();
    let directory = if use_local_folder.unwrap_or(false) {
        let terminal = std::sync::Arc::clone(&terminal);
        Some(
            tauri::async_runtime::spawn_blocking(move || {
                terminal
                    .remote
                    .local_browser
                    .lock()
                    .map_err(|_| "sftp_local")?
                    .as_ref()
                    .ok_or("sftp_local")?
                    .current_directory()
            })
            .await
            .map_err(|_| "sftp_local".to_owned())??,
        )
    } else {
        None
    };
    let Some(local) =
        crate::files::choose(window, crate::files::Choice::Download { name, directory }).await?
    else {
        return Ok(None);
    };
    crate::sftp::start(terminal, path, local, false, false).map(Some)
}
#[tauri::command]
pub async fn editor_pick_local(
    window: tauri::WebviewWindow,
) -> Result<Option<(String, String)>, String> {
    let Some(path) = crate::files::choose(window, crate::files::Choice::Upload).await? else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || {
        use std::io::Read;
        const MAX_BYTES: u64 = 2 * 1024 * 1024;
        let metadata = std::fs::symlink_metadata(&path).map_err(|_| "sftp_local")?;
        if !metadata.is_file() || crate::local_files::is_link(&metadata) {
            return Err("editor_type".into());
        }
        let path = std::fs::canonicalize(path).map_err(|_| "sftp_local")?;
        let file = crate::local_files::open_verified_file(&path)?;
        let mut bytes = Vec::new();
        file.take(MAX_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "sftp_local")?;
        if bytes.len() as u64 > MAX_BYTES || bytes.contains(&0) {
            return Err("editor_type".into());
        }
        let text = String::from_utf8(bytes).map_err(|_| "editor_encoding")?;
        Ok(Some((
            crate::local_files::windows_display_path(&path),
            text,
        )))
    })
    .await
    .map_err(|_| "sftp_local".to_owned())?
}

#[tauri::command]
pub async fn editor_open(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    path: String,
) -> Result<crate::document::View, String> {
    let terminal = state.get(&id)?;
    tauri::async_runtime::spawn_blocking(move || crate::document::open(&terminal, &path))
        .await
        .map_err(|_| "sftp_failed".to_owned())?
}
#[tauri::command]
pub async fn editor_save(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    token: String,
    text: String,
) -> Result<(), String> {
    let terminal = state.get(&id)?;
    tauri::async_runtime::spawn_blocking(move || crate::document::save(&terminal, &token, text))
        .await
        .map_err(|_| "sftp_failed".to_owned())?
}
#[tauri::command]
pub fn editor_close(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    token: String,
    discard_external: Option<bool>,
) -> Result<(), String> {
    {
        let terminal = state.get(&id)?;
        crate::document::close(&terminal, &token, discard_external.unwrap_or(false))
    }
}
#[tauri::command]
pub async fn editor_external(
    state: State<'_, crate::ssh::SshManager>,
    app: tauri::AppHandle,
    id: String,
    token: String,
) -> Result<crate::document::ExternalCopy, String> {
    let terminal = state.get(&id)?;
    use tauri::Manager;
    let preferences = app
        .state::<AppState>()
        .preferences
        .lock()
        .map_err(|_| "preferences_invalid")?
        .read()?
        .ok_or("preferences_invalid")?;
    if preferences.editor == "integrated" || preferences.editor_path.is_empty() {
        return Err("invalid_editor".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        crate::document::external(&terminal, &token, preferences.editor_path)
    })
    .await
    .map_err(|_| "editor_launch".to_owned())?
}
#[tauri::command]
pub async fn editor_reload_external(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    token: String,
) -> Result<String, String> {
    let terminal = state.get(&id)?;
    tauri::async_runtime::spawn_blocking(move || {
        crate::document::reload_external(&terminal, &token)
    })
    .await
    .map_err(|_| "sftp_failed".to_owned())?
}
#[tauri::command]
pub async fn sftp_mkdir(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    directory: String,
    name: String,
) -> Result<(), String> {
    let terminal = state.get(&id)?;
    if name.is_empty()
        || name.len() > 255
        || name == "."
        || name == ".."
        || name.contains(['/', '\\'])
        || name.chars().any(|c| c.is_control())
    {
        return Err("sftp_path".into());
    }
    let target = crate::sftp::path(&format!("{}/{}", directory.trim_end_matches('/'), name))?;
    tauri::async_runtime::spawn_blocking(move || {
        let _gate = terminal.remote.gate.try_lock().map_err(|_| "sftp_busy")?;
        let subsystem = crate::sftp::subsystem(&terminal)?;
        let sftp = subsystem.as_ref().ok_or("sftp_failed")?;
        crate::sftp::retry(&terminal, None, || sftp.mkdir(&target, 0o700))
    })
    .await
    .map_err(|_| "sftp_failed".to_owned())?
}
#[tauri::command]
pub async fn editor_reload(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    token: String,
) -> Result<crate::document::View, String> {
    let terminal = state.get(&id)?;
    tauri::async_runtime::spawn_blocking(move || crate::document::reload(&terminal, &token))
        .await
        .map_err(|_| "sftp_failed".to_owned())?
}
#[tauri::command]
pub fn get_workspace(app: tauri::AppHandle) -> Result<Option<crate::workspace::Workspace>, String> {
    use tauri::Manager;
    crate::workspace::read(&crate::app_data::directory(&app)?.join("workspace.json"))
}
#[tauri::command]
pub fn save_workspace(
    app: tauri::AppHandle,
    workspace: crate::workspace::Workspace,
) -> Result<(), String> {
    use tauri::Manager;
    crate::workspace::save(
        &crate::app_data::directory(&app)?.join("workspace.json"),
        workspace,
    )
}
#[tauri::command]
pub fn set_title_bar_appearance(window: tauri::WebviewWindow, dark: bool, custom: bool) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Graphics::Dwm::{
            DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR,
        };
        let Ok(hwnd) = window.hwnd() else { return };
        // COLORREF packs colours as 0x00BBGGRR. Keep the native window frame.
        let (caption, text): (u32, u32) = if !custom {
            (u32::MAX, u32::MAX) // Use the system colours in high contrast.
        } else if dark {
            (0x002b1d14, 0x00efe3db)
        } else {
            (0x00ffffff, 0x00473023)
        };
        for (attribute, colour) in [(DWMWA_CAPTION_COLOR, caption), (DWMWA_TEXT_COLOR, text)] {
            // Older Windows versions ignore unsupported caption attributes.
            unsafe {
                DwmSetWindowAttribute(
                    hwnd.0 as _,
                    attribute as u32,
                    (&colour as *const u32).cast(),
                    size_of::<u32>() as u32,
                );
            }
        }
    }
    #[cfg(not(windows))]
    let _ = (window, dark, custom);
}

#[tauri::command]
pub fn ui_ready(window: tauri::WebviewWindow) -> Result<(), String> {
    window.show().map_err(|_| "window_unavailable".into())
}
#[tauri::command]
pub fn get_snippets(app: tauri::AppHandle) -> Result<crate::snippets::Library, String> {
    crate::snippets::read(&crate::app_data::directory(&app)?.join("commands.json"))
}
#[tauri::command]
pub fn save_snippets(
    app: tauri::AppHandle,
    library: crate::snippets::Library,
) -> Result<crate::snippets::Library, String> {
    crate::snippets::save(
        &crate::app_data::directory(&app)?.join("commands.json"),
        library,
    )
}
#[tauri::command]
pub async fn pick_snippet_import(
    window: tauri::WebviewWindow,
) -> Result<Option<crate::snippets::Library>, String> {
    let Some(path) = crate::files::choose(window, crate::files::Choice::ImportCommands).await?
    else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || crate::snippets::read_import(&path).map(Some))
        .await
        .map_err(|_| "snippets_invalid".to_string())?
}

#[tauri::command]
pub fn import_snippets(
    app: tauri::AppHandle,
    library: crate::snippets::Library,
) -> Result<crate::snippets::Library, String> {
    crate::snippets::merge(
        &crate::app_data::directory(&app)?.join("commands.json"),
        library,
    )
}

#[tauri::command]
pub async fn export_snippets(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
) -> Result<bool, String> {
    let source = crate::app_data::directory(&app)?.join("commands.json");
    let Some(path) = crate::files::choose(window, crate::files::Choice::ExportCommands).await?
    else {
        return Ok(false);
    };
    tauri::async_runtime::spawn_blocking(move || {
        let library = crate::snippets::read(&source)?;
        let bytes = serde_json::to_vec_pretty(&library).map_err(|_| "snippets_invalid")?;
        crate::atomic::write(&path, &bytes).map_err(|_| "snippets_save_failed")?;
        Ok(true)
    })
    .await
    .map_err(|_| "snippets_save_failed".to_string())?
}

#[tauri::command]
pub async fn editor_external_state(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    token: String,
    previous_digest: String,
) -> Result<crate::document::ExternalState, String> {
    let terminal = state.get(&id)?;
    tauri::async_runtime::spawn_blocking(move || {
        crate::document::external_state(&terminal, &token, &previous_digest)
    })
    .await
    .map_err(|_| "sftp_failed".to_owned())?
}
#[tauri::command]
pub async fn sftp_file_action(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    path: String,
    action: String,
) -> Result<(), String> {
    let terminal = state.get(&id)?;
    tauri::async_runtime::spawn_blocking(move || {
        crate::sftp::file_action(&terminal, &path, &action)
    })
    .await
    .map_err(|_| "sftp_failed".to_owned())?
}
#[tauri::command]
pub async fn ssh_monitor(
    app: tauri::AppHandle,
    id: String,
) -> Result<crate::monitor::Sample, String> {
    use tauri::Manager;
    let terminal = app.state::<crate::ssh::SshManager>().get(&id)?;
    tauri::async_runtime::spawn_blocking(move || crate::monitor::sample(&terminal))
        .await
        .map_err(|_| "monitor_unavailable".to_string())?
}
#[tauri::command]
pub async fn tunnel_start(
    app: tauri::AppHandle,
    id: String,
    config: crate::tunnels::Config,
) -> Result<crate::tunnels::Info, String> {
    use tauri::Manager;
    let terminal = app.state::<crate::ssh::SshManager>().get(&id)?;
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<crate::tunnels::Tunnels>()
            .start(id, terminal, config)
    })
    .await
    .map_err(|_| "tunnel_state".to_string())?
}
#[tauri::command]
pub fn tunnel_list(
    state: State<'_, crate::tunnels::Tunnels>,
    id: String,
) -> Vec<crate::tunnels::Info> {
    state.list(&id)
}
#[tauri::command]
pub fn tunnel_stop(state: State<'_, crate::tunnels::Tunnels>, id: String) {
    state.stop(&id)
}
#[tauri::command]
pub async fn sftp_upload_folder(
    state: State<'_, crate::ssh::SshManager>,
    window: tauri::WebviewWindow,
    id: String,
    directory: String,
    overwrite: bool,
    conflict_policy: Option<String>,
) -> Result<Option<String>, String> {
    let policy = crate::sftp::UploadConflictPolicy::parse(conflict_policy.as_deref())?;
    let terminal = state.get(&id)?;
    crate::sftp::path(&directory)?;
    let Some(local) = crate::files::choose(window, crate::files::Choice::UploadFolder).await?
    else {
        return Ok(None);
    };
    crate::sftp::start_managed_folder(terminal, directory, local, overwrite, false, policy).map(Some)
}

#[tauri::command]
pub async fn open_project_link(app: tauri::AppHandle, page: String) -> Result<(), String> {
    let suffix = match page.as_str() {
        "project" => "",
        "changelog" => concat!("/releases/tag/v", env!("CARGO_PKG_VERSION")),
        "updates" => "/releases",
        "documentation" => "#readme",
        _ => return Err("invalid_project_link".into()),
    };
    let url = format!("https://github.com/TomateMozzarella/TermiX{suffix}");
    #[cfg(windows)]
    {
        use windows_sys::Win32::{
            System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE},
            UI::Shell::{ShellExecuteExW, SHELLEXECUTEINFOW},
        };
        let (sender, receiver) = tokio::sync::oneshot::channel();
        app.run_on_main_thread(move || {
            let open = || {
                let target: Vec<u16> = url.encode_utf16().chain(Some(0)).collect();
                // Windows opens the allowlisted HTTPS URL using its registered handler.
                let result = unsafe {
                    let initialized = CoInitializeEx(std::ptr::null(), (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32);
                    if initialized < 0 {
                        return Err("open_project_link_failed".to_string());
                    }
                    let mut launch: SHELLEXECUTEINFOW = std::mem::zeroed();
                    launch.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
                    launch.lpFile = target.as_ptr();
                    launch.nShow = 1; // SW_SHOWNORMAL
                    let result = ShellExecuteExW(&mut launch);
                    CoUninitialize();
                    result
                };
                if result == 0 {
                    Err("open_project_link_failed".into())
                } else {
                    Ok(())
                }
            };
            let _ = sender.send(open());
        }).map_err(|_| "open_project_link_failed")?;
        receiver.await.map_err(|_| "open_project_link_failed".to_string())?
    }
    #[cfg(not(windows))]
    let _ = app;
    #[cfg(target_os = "linux")]
    let opener = "xdg-open";
    #[cfg(target_os = "macos")]
    let opener = "open";
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    return Err("open_project_link_failed".into());
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        let mut child = std::process::Command::new(opener)
            .arg(url)
            .spawn()
            .map_err(|_| "open_project_link_failed".to_string())?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

#[tauri::command]
pub fn write_terminal_clipboard(window: tauri::WebviewWindow, text: String) -> Result<(), &'static str> {
    const LIMIT: usize = 8 * 1024 * 1024;
    if text.len() > LIMIT {
        return Err("clipboard_too_large");
    }
    if text.contains('\0') {
        return Err("clipboard_unavailable");
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::{
            Foundation::GlobalFree,
            System::{
                DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
                Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE},
                Ole::CF_UNICODETEXT,
            },
        };

        let owner = window.hwnd().map_err(|_| "clipboard_unavailable")?.0;
        let units: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        // Allocate and fill the movable buffer before opening the clipboard.
        // On success the clipboard owns it; otherwise this function frees it.
        unsafe {
            let buffer = GlobalAlloc(GMEM_MOVEABLE, units.len() * size_of::<u16>());
            if buffer.is_null() {
                return Err("clipboard_unavailable");
            }
            let pointer = GlobalLock(buffer).cast::<u16>();
            if pointer.is_null() {
                GlobalFree(buffer);
                return Err("clipboard_unavailable");
            }
            std::ptr::copy_nonoverlapping(units.as_ptr(), pointer, units.len());
            GlobalUnlock(buffer);
            if OpenClipboard(owner as windows_sys::Win32::Foundation::HWND) == 0 {
                GlobalFree(buffer);
                return Err("clipboard_unavailable");
            }
            let written = EmptyClipboard() != 0
                && !SetClipboardData(CF_UNICODETEXT.into(), buffer).is_null();
            CloseClipboard();
            if written {
                Ok(())
            } else {
                GlobalFree(buffer);
                Err("clipboard_unavailable")
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        Err("clipboard_unavailable")
    }
}

#[tauri::command]
pub fn read_terminal_clipboard() -> Result<String, &'static str> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::{
            DataExchange::{
                CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
            },
            Memory::{GlobalLock, GlobalSize, GlobalUnlock},
            Ole::CF_UNICODETEXT,
        };
        const LIMIT: usize = 256 * 1024;
        // Clipboard and memory handles are valid only until unlocked and closed on this thread.
        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return Err("clipboard_unavailable");
            }
            let result = (|| {
                if IsClipboardFormatAvailable(CF_UNICODETEXT.into()) == 0 {
                    return Ok(String::new());
                }
                let handle = GetClipboardData(CF_UNICODETEXT.into());
                if handle.is_null() {
                    return Err("clipboard_unavailable");
                }
                let units = (GlobalSize(handle) / 2).min(LIMIT + 1);
                if units == 0 {
                    return Err("clipboard_unavailable");
                }
                let pointer = GlobalLock(handle).cast::<u16>();
                if pointer.is_null() {
                    return Err("clipboard_unavailable");
                }
                let data = std::slice::from_raw_parts(pointer, units);
                let text = data
                    .iter()
                    .position(|&unit| unit == 0)
                    .ok_or("clipboard_too_large")
                    .map(|end| String::from_utf16_lossy(&data[..end]));
                GlobalUnlock(handle);
                let text = text?;
                if text.len() > LIMIT {
                    return Err("clipboard_too_large");
                }
                Ok(text)
            })();
            CloseClipboard();
            result
        }
    }
    #[cfg(not(windows))]
    Err("clipboard_unavailable")
}
