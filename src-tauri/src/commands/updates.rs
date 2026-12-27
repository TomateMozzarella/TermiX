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
