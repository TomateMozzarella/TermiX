use crate::error::AppError;
use tauri::State;

#[tauri::command]
pub async fn sftp_terminal_directory(
    state: State<'_, crate::ssh::SshManager>, id: String, pid: u32,
) -> Result<String, AppError> {
    let terminal = state.get(&id)?;
    tauri::async_runtime::spawn_blocking(move || crate::sftp::terminal_directory(&terminal, pid))
        .await.map_err(|_| "sftp_failed")?.map_err(AppError::from)
}

#[tauri::command]
pub async fn sftp_local_open(
    state: State<'_, crate::ssh::SshManager>,
    window: tauri::WebviewWindow,
    id: String,
) -> Result<Option<crate::local_files::Listing>, AppError> {
    let terminal = state.get(&id)?;
    let Some(path) = crate::files::choose(window, crate::files::Choice::UploadFolder).await? else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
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
        .map_err(AppError::from)
}

#[tauri::command]
pub async fn sftp_local_list(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    token: Option<String>,
    up: bool,
    path: Option<String>,
) -> Result<crate::local_files::Listing, AppError> {
    let terminal = state.get(&id)?;
    tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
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
        .map_err(AppError::from)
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
) -> Result<String, AppError> {
    let terminal = state.get(&id)?;
    let remote = crate::sftp::path(&directory)?;
    let policy = crate::sftp::UploadConflictPolicy::parse(conflict_policy.as_deref())?;
    tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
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
        .map_err(AppError::from)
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
) -> Result<String, AppError> {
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
    tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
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
        .map_err(AppError::from)
}

#[tauri::command]
pub async fn sftp_list(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    path: String,
    details: Option<bool>,
) -> Result<crate::sftp::Listing, AppError> {
    let terminal = state.get(&id)?;
    tauri::async_runtime::spawn_blocking(move || crate::sftp::list_with_details(&terminal, &path, details.unwrap_or(false)))
        .await
        .map_err(|_| "sftp_failed".to_owned())?
        .map_err(AppError::from)
}

#[tauri::command]
pub fn sftp_progress(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
) -> Result<Option<crate::sftp::Progress>, AppError> {
    let terminal = state.get(&id)?;
    crate::sftp::progress(&terminal).map_err(AppError::from)
}

#[tauri::command]
pub fn sftp_queue(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
) -> Result<crate::sftp::QueueSnapshot, AppError> {
    let terminal = state.get(&id)?;
    crate::sftp::queue_snapshot(&terminal).map_err(AppError::from)
}

#[tauri::command]
pub fn sftp_pause_transfer(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    transfer: String,
    paused: bool,
) -> Result<(), AppError> {
    let terminal = state.get(&id)?;
    crate::sftp::set_transfer_paused(&terminal, &transfer, paused).map_err(AppError::from)
}

#[tauri::command]
pub fn sftp_resolve_upload_conflict(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    transfer: String,
    conflict: String,
    replace: bool,
) -> Result<(), AppError> {
    let terminal = state.get(&id)?;
    crate::sftp::resolve_upload_conflict(&terminal, &transfer, &conflict, replace).map_err(AppError::from)
}

#[tauri::command]
pub fn sftp_cancel(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    transfer: String,
) -> Result<(), AppError> {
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
) -> Result<Option<String>, AppError> {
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
    crate::sftp::start_upload(terminal, destination, local, overwrite, policy).map(Some).map_err(AppError::from)
}

#[tauri::command]
pub async fn sftp_download(
    state: State<'_, crate::ssh::SshManager>,
    window: tauri::WebviewWindow,
    id: String,
    path: String,
    use_local_folder: Option<bool>,
) -> Result<Option<String>, AppError> {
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
            tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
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
    crate::sftp::start(terminal, path, local, false, false).map(Some).map_err(AppError::from)
}

#[tauri::command]
pub async fn sftp_mkdir(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    directory: String,
    name: String,
) -> Result<(), AppError> {
    let terminal = state.get(&id)?;
    crate::sftp::validate_name(&name)?;
    let target = crate::sftp::path(&format!("{}/{}", directory.trim_end_matches('/'), name))?;
    tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
        let _gate = terminal.remote.gate.try_lock().map_err(|_| "sftp_busy")?;
        let subsystem = crate::sftp::subsystem(&terminal)?;
        let sftp = subsystem.as_ref().ok_or("sftp_failed")?;
        crate::sftp::retry(&terminal, None, || sftp.mkdir(&target, 0o700))
    })
    .await
    .map_err(|_| "sftp_failed".to_owned())?
        .map_err(AppError::from)
}

#[tauri::command]
pub fn sftp_start_delete(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    path: String,
) -> Result<String, AppError> {
    let terminal = state.get(&id)?;
    crate::sftp::start_deletion(terminal, path).map_err(AppError::from)
}

#[tauri::command]
pub async fn sftp_file_action(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    path: String,
    action: String,
    name: Option<String>,
) -> Result<(), AppError> {
    let terminal = state.get(&id)?;
    tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
        if action == "rename" {
            return crate::sftp::rename_entry(&terminal, &path, name.as_deref().ok_or("sftp_path")?);
        }
        crate::sftp::file_action(&terminal, &path, &action)
    })
    .await
    .map_err(|_| "sftp_failed".to_owned())?
        .map_err(AppError::from)
}

#[tauri::command]
pub async fn sftp_upload_folder(
    state: State<'_, crate::ssh::SshManager>,
    window: tauri::WebviewWindow,
    id: String,
    directory: String,
    overwrite: bool,
    conflict_policy: Option<String>,
) -> Result<Option<String>, AppError> {
    let policy = crate::sftp::UploadConflictPolicy::parse(conflict_policy.as_deref())?;
    let terminal = state.get(&id)?;
    crate::sftp::path(&directory)?;
    let Some(local) = crate::files::choose(window, crate::files::Choice::UploadFolder).await?
    else {
        return Ok(None);
    };
    crate::sftp::start_managed_folder(terminal, directory, local, overwrite, false, policy).map(Some).map_err(AppError::from)
}
