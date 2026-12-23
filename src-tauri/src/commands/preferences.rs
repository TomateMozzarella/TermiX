use tauri::State;
use crate::{error::AppError, AppState};

#[tauri::command]
pub fn get_preferences(
    state: State<'_, AppState>,
) -> Result<Option<crate::preferences::Preferences>, AppError> {
    state
        .preferences
        .lock()
        .map_err(|_| "preferences_read_failed")?
        .read().map_err(AppError::from)
}

#[tauri::command]
pub fn save_preferences(
    state: State<'_, AppState>,
    preferences: crate::preferences::Preferences,
) -> Result<crate::preferences::Preferences, AppError> {
    state
        .preferences
        .lock()
        .map_err(|_| "preferences_save_failed")?
        .save(preferences).map_err(AppError::from)
}

#[tauri::command]
pub fn get_workspace(app: tauri::AppHandle) -> Result<Option<crate::workspace::Workspace>, AppError> {
    crate::workspace::read(&crate::app_data::directory(&app)?.join("workspace.json")).map_err(AppError::from)
}

#[tauri::command]
pub fn save_workspace(
    app: tauri::AppHandle,
    workspace: crate::workspace::Workspace,
) -> Result<(), AppError> {
    crate::workspace::save(
        &crate::app_data::directory(&app)?.join("workspace.json"),
        workspace,
    ).map_err(AppError::from)
}
