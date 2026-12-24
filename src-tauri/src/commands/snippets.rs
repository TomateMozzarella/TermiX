use crate::error::AppError;
use super::on_disk;
#[tauri::command]
pub async fn get_snippets(app: tauri::AppHandle) -> Result<crate::snippets::Library, AppError> {
    on_disk("snippets_invalid", move || {
        crate::snippets::read(&crate::app_data::directory(&app)?.join("commands.json")).map_err(AppError::from)
    }).await
}

#[tauri::command]
pub async fn save_snippets(
    app: tauri::AppHandle,
    library: crate::snippets::Library,
    expected: crate::snippets::Library,
) -> Result<crate::snippets::Library, AppError> {
    on_disk("snippets_save_failed", move || {
        crate::snippets::save_checked(
            &crate::app_data::directory(&app)?.join("commands.json"), library, &expected,
        ).map_err(AppError::from)
    }).await
}

#[tauri::command]
pub async fn pick_snippet_import(
    window: tauri::WebviewWindow,
) -> Result<Option<crate::snippets::Library>, AppError> {
    let Some(path) = crate::files::choose(window, crate::files::Choice::ImportCommands).await?
    else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || crate::snippets::read_import(&path).map(Some))
        .await
        .map_err(|_| "snippets_invalid".to_string())?
        .map_err(AppError::from)
}

#[tauri::command]
pub async fn import_snippets(
    app: tauri::AppHandle,
    library: crate::snippets::Library,
) -> Result<crate::snippets::Library, AppError> {
    on_disk("snippets_save_failed", move || {
        crate::snippets::merge(&crate::app_data::directory(&app)?.join("commands.json"), library)
            .map_err(AppError::from)
    }).await
}

#[tauri::command]
pub async fn export_snippets(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
) -> Result<bool, AppError> {
    let source = crate::app_data::directory(&app)?.join("commands.json");
    let Some(path) = crate::files::choose(window, crate::files::Choice::ExportCommands).await?
    else {
        return Ok(false);
    };
    tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
        let library = crate::snippets::read(&source)?;
        let bytes = serde_json::to_vec_pretty(&library).map_err(|_| "snippets_invalid")?;
        crate::atomic::write(&path, &bytes).map_err(|_| "snippets_save_failed")?;
        Ok(true)
    })
    .await
    .map_err(|_| "snippets_save_failed".to_string())?
        .map_err(AppError::from)
}
