use crate::error::AppError;
use tauri::State;
use crate::AppState;

#[tauri::command]
pub async fn editor_terminal_output(app: tauri::AppHandle, text: String) -> Result<(), AppError> {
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
    tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
        app.state::<crate::document::OutputCopies>()
            .open(&preferences.editor_path, &text)
    })
    .await
    .map_err(|_| "editor_launch".to_owned())?
        .map_err(AppError::from)
}

#[tauri::command]
pub async fn choose_editor(window: tauri::WebviewWindow) -> Result<Option<String>, AppError> {
    let Some(path) = crate::files::choose(window, crate::files::Choice::Editor).await? else {
        return Ok(None);
    };
    let path = path.to_string_lossy().to_string();
    crate::editors::validate_path(&path, true)?;
    Ok(Some(path))
}

#[tauri::command]
pub async fn detect_editor(editor: String) -> Result<Option<String>, AppError> {
    tauri::async_runtime::spawn_blocking(move || crate::editors::detect(&editor))
        .await
        .map_err(|_| "invalid_editor".to_string())?
        .map_err(AppError::from)
}

#[tauri::command]
pub async fn editor_pick_local(
    window: tauri::WebviewWindow,
) -> Result<Option<(String, String)>, AppError> {
    let Some(path) = crate::files::choose(window, crate::files::Choice::Upload).await? else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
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
        .map_err(AppError::from)
}

#[tauri::command]
pub async fn editor_open(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    path: String,
) -> Result<crate::document::View, AppError> {
    let terminal = state.get(&id)?;
    tauri::async_runtime::spawn_blocking(move || crate::document::open(&terminal, &path))
        .await
        .map_err(|_| "sftp_failed".to_owned())?
        .map_err(AppError::from)
}

#[tauri::command]
pub async fn editor_save(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    token: String,
    text: String,
) -> Result<(), AppError> {
    let terminal = state.get(&id)?;
    tauri::async_runtime::spawn_blocking(move || crate::document::save(&terminal, &token, text))
        .await
        .map_err(|_| "sftp_failed".to_owned())?
        .map_err(AppError::from)
}

#[tauri::command]
pub fn editor_close(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    token: String,
    discard_external: Option<bool>,
) -> Result<(), AppError> {
    {
        let terminal = state.get(&id)?;
        crate::document::close(&terminal, &token, discard_external.unwrap_or(false)).map_err(AppError::from)
    }
}

#[tauri::command]
pub async fn editor_external(
    state: State<'_, crate::ssh::SshManager>,
    app: tauri::AppHandle,
    id: String,
    token: String,
) -> Result<crate::document::ExternalCopy, AppError> {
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
    let root = crate::app_data::directory(&app)?;
    tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
        crate::document::external(&terminal, &token, preferences.editor_path, &root)
    })
    .await
    .map_err(|_| "editor_launch".to_owned())?
        .map_err(AppError::from)
}

#[tauri::command]
pub async fn editor_reload_external(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    token: String,
) -> Result<String, AppError> {
    let terminal = state.get(&id)?;
    tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
        crate::document::reload_external(&terminal, &token)
    })
    .await
    .map_err(|_| "sftp_failed".to_owned())?
        .map_err(AppError::from)
}

#[tauri::command]
pub async fn editor_reload(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    token: String,
) -> Result<crate::document::View, AppError> {
    let terminal = state.get(&id)?;
    tauri::async_runtime::spawn_blocking(move || crate::document::reload(&terminal, &token))
        .await
        .map_err(|_| "sftp_failed".to_owned())?
        .map_err(AppError::from)
}

#[tauri::command]
pub async fn editor_external_state(
    state: State<'_, crate::ssh::SshManager>,
    id: String,
    token: String,
    previous_digest: String,
) -> Result<crate::document::ExternalState, AppError> {
    let terminal = state.get(&id)?;
    tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
        crate::document::external_state(&terminal, &token, &previous_digest)
    })
    .await
    .map_err(|_| "sftp_failed".to_owned())?
        .map_err(AppError::from)
}

#[tauri::command]
pub async fn editor_recovery_copies(app: tauri::AppHandle) -> Result<Vec<crate::document::RecoveryCopy>, AppError> {
    let root = crate::app_data::directory(&app)?;
    tauri::async_runtime::spawn_blocking(move || crate::document::recovery_copies(&root))
        .await
        .map_err(|_| "sftp_local".to_owned())?
        .map_err(AppError::from)
}

#[tauri::command]
pub async fn editor_discard_recovery(app: tauri::AppHandle, id: String) -> Result<(), AppError> {
    let root = crate::app_data::directory(&app)?;
    super::on_disk("sftp_local", move || {
        crate::document::discard_recovery(&root, &id).map_err(AppError::from)
    }).await
}
