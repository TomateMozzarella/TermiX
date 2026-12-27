pub(crate) mod sessions;
pub(crate) mod preferences;
pub(crate) mod terminal;
pub(crate) mod ssh;
pub(crate) mod editors;
pub(crate) mod sftp;
pub(crate) mod desktop;
pub(crate) mod snippets;
pub(crate) mod updates;

async fn on_disk<T: Send + 'static>(
    fallback: &'static str,
    operation: impl FnOnce() -> Result<T, crate::error::AppError> + Send + 'static,
) -> Result<T, crate::error::AppError> {
    tauri::async_runtime::spawn_blocking(operation)
        .await
        .map_err(|_| crate::error::AppError::from(fallback))?
}
