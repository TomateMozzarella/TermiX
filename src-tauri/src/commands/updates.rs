use crate::{error::AppError, updates::{self, DownloadStatus, ReleaseInfo, Updates}};
use tauri::{AppHandle, State};

#[tauri::command]
pub async fn update_check(app: AppHandle) -> Result<Option<ReleaseInfo>, AppError> {
    updates::update_check(app).await
}

#[tauri::command]
pub fn update_progress(state: State<'_, Updates>) -> Result<Option<DownloadStatus>, AppError> {
    updates::update_progress(state)
}

#[tauri::command]
pub async fn update_download(app: AppHandle, state: State<'_, Updates>, version: String) -> Result<(), AppError> {
    updates::update_download(app, state, version).await
}

#[tauri::command]
pub fn update_cancel(state: State<'_, Updates>) -> Result<(), AppError> {
    updates::update_cancel(state)
}

#[tauri::command]
pub async fn update_install(
    state: State<'_, Updates>, ssh: State<'_, crate::ssh::SshManager>,
    tunnels: State<'_, crate::tunnels::Tunnels>, version: String,
) -> Result<(), AppError> {
    updates::update_install(state, ssh, tunnels, version).await
}

#[tauri::command]
pub fn update_notify(
    app: AppHandle, state: State<'_, crate::AppState>, version: String,
) -> Result<bool, AppError> {
    #[cfg(windows)]
    {
        use tauri_plugin_notification::NotificationExt;
        if version.len() > 32 {
            return Ok(false);
        }
        let version = semver::Version::parse(&version).map_err(|_| "update_metadata")?;
        if !version.pre.is_empty() || !version.build.is_empty() || version <= app.package_info().version {
            return Ok(false);
        }
        let prefs = state.preferences.lock().map_err(|_| "preferences_invalid")?.read()?;
        let Some(prefs) = prefs.filter(|prefs| prefs.desktop_update_notifications) else {
            return Ok(false);
        };
        let title = if prefs.language == "de" {
            format!("TermiX {version} ist verfügbar")
        } else {
            format!("TermiX {version} is available")
        };
        let body = if prefs.language == "de" {
            "Öffne Einstellungen → Updates für Details."
        } else {
            "Open Settings → Updates for details."
        };
        Ok(app.notification().builder().title(title).body(body).show().is_ok())
    }
    #[cfg(not(windows))]
    {
        let _ = (app, state, version);
        Ok(false)
    }
}
