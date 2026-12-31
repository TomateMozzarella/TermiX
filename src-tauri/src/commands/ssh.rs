use crate::error::AppError;
use tauri::State;

#[tauri::command]
pub async fn ssh_probe(
    app: tauri::AppHandle,
    host: String,
    port: u16,
) -> Result<crate::ssh::Probe, AppError> {
    tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
        use tauri::Manager;
        app.state::<crate::ssh::SshManager>().probe(&host, port)
    })
    .await
    .map_err(|_| "ssh_failed".to_string())?
        .map_err(AppError::from)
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
) -> Result<String, AppError> {
    tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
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
        .map_err(AppError::from)
}

#[tauri::command]
pub async fn ssh_forget_password(host: String, port: u16, username: String) -> Result<(), AppError> {
    let host = crate::ssh::validate_endpoint(&host, port)?;
    tauri::async_runtime::spawn_blocking(move || crate::vault::delete(&host, port, &username))
        .await
        .map_err(|_| "vault_failed".to_string())?
        .map_err(AppError::from)
}

#[tauri::command]
pub async fn ssh_monitor(
    app: tauri::AppHandle,
    id: String,
) -> Result<crate::monitor::Sample, AppError> {
    use tauri::Manager;
    let terminal = app.state::<crate::ssh::SshManager>().get(&id)?;
    tauri::async_runtime::spawn_blocking(move || crate::monitor::sample(&terminal))
        .await
        .map_err(|_| "monitor_unavailable".to_string())?
        .map_err(AppError::from)
}

#[tauri::command]
pub async fn tunnel_start(
    app: tauri::AppHandle,
    id: String,
    config: crate::tunnels::Config,
) -> Result<crate::tunnels::Info, AppError> {
    use tauri::Manager;
    let terminal = app.state::<crate::ssh::SshManager>().get(&id)?;
    tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
        app.state::<crate::tunnels::Tunnels>()
            .start(id, terminal, config)
    })
    .await
    .map_err(|_| "tunnel_state".to_string())?
        .map_err(AppError::from)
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
pub async fn ssh_maintenance_entries(
    app: tauri::AppHandle,
) -> Result<Vec<crate::ssh::maintenance::Entry>, AppError> {
    use tauri::Manager;
    super::on_disk("ssh_maintenance_failed", move || {
        let state = app.state::<crate::AppState>();
        let store = state.sessions.lock().map_err(|_| AppError::LockPoisoned)?;
        store.with_saved_profiles(|profiles| {
            Ok(app.state::<crate::ssh::SshManager>().maintenance_entries(profiles)?)
        })
    }).await
}

#[tauri::command]
pub async fn ssh_remove_maintenance_entry(
    app: tauri::AppHandle,
    kind: crate::ssh::maintenance::EntryKind,
    id: String,
    detail: String,
) -> Result<(), AppError> {
    use tauri::Manager;
    super::on_disk("ssh_maintenance_failed", move || {
        let state = app.state::<crate::AppState>();
        let store = state.sessions.lock().map_err(|_| AppError::LockPoisoned)?;
        store.with_saved_profiles(|profiles| {
            Ok(app.state::<crate::ssh::SshManager>().remove_maintenance_entry(profiles, kind, &id, &detail)?)
        })
    }).await
}
