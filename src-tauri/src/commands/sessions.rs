use tauri::{AppHandle, Manager, State};
use crate::AppState;
use crate::error::AppError;
use crate::models::Session;
use crate::storage::SessionStore;
use super::on_disk;

async fn update_catalog<T: Send + 'static>(
    app: AppHandle,
    operation: impl FnOnce(&mut SessionStore) -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    on_disk("session_save_failed", move || {
        let state = app.state::<AppState>();
        let mut store = state.sessions.lock().map_err(|_| AppError::LockPoisoned)?;
        operation(&mut store)
    }).await
}

#[tauri::command]
pub fn take_launch_session(state: State<'_, AppState>) -> Result<Option<Session>, AppError> {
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
pub async fn create_session_shortcut(app: tauri::AppHandle, id: String) -> Result<(), AppError> {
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
    tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
        crate::shortcut::create(&session.id, &session.name)
    })
    .await
    .map_err(|_| "shortcut_failed")?
        .map_err(AppError::from)
}

#[tauri::command]
pub async fn ping_session(
    app: tauri::AppHandle,
    id: String,
) -> Result<crate::ping::PingResult, AppError> {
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
        .map_err(AppError::from)
}

#[tauri::command]
pub fn open_rdp_session(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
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
pub fn list_sessions(state: State<'_, AppState>) -> Result<Vec<Session>, AppError> {
    let store = state.sessions.lock().map_err(|_| AppError::LockPoisoned)?;
    Ok(store.all())
}

#[tauri::command]
pub async fn save_session(app: AppHandle, session: Session) -> Result<Session, AppError> {
    update_catalog(app, move |store| store.upsert(session)).await
}

#[tauri::command]
pub async fn delete_session(app: AppHandle, id: String) -> Result<(), AppError> {
    update_catalog(app, move |store| store.delete(&id)).await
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
pub async fn reload_catalog(app: AppHandle) -> Result<crate::models::Catalog, AppError> {
    update_catalog(app, SessionStore::reload).await
}

#[tauri::command]
pub async fn save_folder(
    app: AppHandle,
    folder: crate::models::Folder,
) -> Result<crate::models::Catalog, AppError> {
    update_catalog(app, move |store| store.save_folder(folder)).await
}

#[tauri::command]
pub async fn delete_folder(
    app: AppHandle,
    id: String,
) -> Result<crate::models::Catalog, AppError> {
    update_catalog(app, move |store| store.delete_folder(&id)).await
}

#[tauri::command]
pub async fn touch_session(
    app: AppHandle,
    id: String,
) -> Result<crate::models::Catalog, AppError> {
    update_catalog(app, move |store| store.touch(&id)).await
}

#[tauri::command]
pub async fn pick_session_import(
    window: tauri::WebviewWindow,
) -> Result<Option<crate::models::Catalog>, AppError> {
    let Some(path) = crate::files::choose(window, crate::files::Choice::Import).await? else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
        crate::storage::SessionStore::read_import(&path)
            .map(Some)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|_| "session_import_failed".to_string())?
        .map_err(AppError::from)
}

#[tauri::command]
pub async fn import_sessions(
    app: AppHandle,
    catalog: crate::models::Catalog,
) -> Result<crate::models::Catalog, AppError> {
    update_catalog(app, move |store| store.import(catalog)).await
}

#[tauri::command]
pub async fn export_sessions(
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
    session_id: Option<String>,
    folder_id: Option<String>,
) -> Result<bool, AppError> {
    let bytes = {
        let store = state.sessions.lock().map_err(|_| "session_save_failed")?;
        if session_id.is_some() || folder_id.is_some() {
            let mut catalog = store.catalog();
            if let Some(folder) = folder_id.as_deref() {
                catalog.sessions.retain(|session| session.folder_id() == Some(folder.as_str()));
            }
            if let Some(session) = session_id.as_deref() {
                catalog.sessions.retain(|item| item.id == session);
                catalog.folders.retain(|folder| {
                    catalog
                        .sessions
                        .iter()
                        .any(|session| session.folder_id() == Some(folder.id.as_str()))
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
    tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
        crate::atomic::write(&path, &bytes)
            .map(|_| true)
            .map_err(|_| "session_export_failed".into())
    })
    .await
    .map_err(|_| "session_export_failed".to_string())?
        .map_err(AppError::from)
}

#[tauri::command]
pub fn normalize_session_address(input: String, fallback: u16) -> Result<crate::address::Endpoint, AppError> {
    crate::address::normalize(&input, fallback).map_err(AppError::from)
}

#[tauri::command]
pub async fn parse_session_import(format: crate::session_import::Format, contents: Vec<u8>, group: String) -> Result<Vec<Session>, AppError> {
    tauri::async_runtime::spawn_blocking(move || crate::session_import::parse(format, &contents, &group))
        .await.map_err(|_| "session_invalid")?
        .map_err(AppError::from)
}
