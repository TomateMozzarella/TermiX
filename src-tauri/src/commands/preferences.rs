use tauri::{AppHandle, Manager};
use crate::{error::AppError, AppState};
use super::on_disk;

#[tauri::command]
pub async fn get_preferences(
    app: AppHandle,
) -> Result<Option<crate::preferences::Preferences>, AppError> {
    on_disk("preferences_read_failed", move || {
        app.state::<AppState>().preferences.lock()
            .map_err(|_| "preferences_read_failed")?.read().map_err(AppError::from)
    }).await
}

#[tauri::command]
pub async fn save_preferences(
    app: AppHandle,
    preferences: crate::preferences::Preferences,
    expected: Option<crate::preferences::Preferences>,
) -> Result<crate::preferences::Preferences, AppError> {
    on_disk("preferences_save_failed", move || {
        app.state::<AppState>().preferences.lock().map_err(|_| "preferences_save_failed")?
            .save_checked(preferences, expected.as_ref()).map_err(AppError::from)
    }).await
}

#[tauri::command]
pub async fn get_workspace(app: AppHandle) -> Result<Option<crate::workspace::Workspace>, AppError> {
    on_disk("workspace_invalid", move || {
        crate::workspace::read(&crate::app_data::directory(&app)?.join("workspace.json")).map_err(AppError::from)
    }).await
}

#[tauri::command]
pub async fn save_workspace(
    app: AppHandle,
    workspace: crate::workspace::Workspace,
    expected: Option<crate::workspace::Workspace>,
) -> Result<(), AppError> {
    on_disk("workspace_save_failed", move || {
        crate::workspace::save_checked(
            &crate::app_data::directory(&app)?.join("workspace.json"), workspace, expected.as_ref(),
        ).map_err(AppError::from)
    }).await
}
