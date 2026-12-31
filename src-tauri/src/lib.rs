mod address;
mod app_data;
mod atomic;
mod commands;
mod document;
mod editors;
mod error;
mod files;
mod local_files;
mod models;
mod monitor;
mod ping;
mod preferences;
mod sftp;
mod shortcut;
mod session_import;
mod snippets;
mod ssh;
mod storage;
mod terminal;
mod tunnels;
#[cfg(any(windows, test))]
mod update_provenance;
mod updates;
mod vault;
mod workspace;
mod platform;

use std::sync::Mutex;
use storage::SessionStore;
use tauri::Manager;

pub struct AppState {
    pub sessions: Mutex<SessionStore>,
    launch_session: Mutex<Option<String>>,
    pub preferences: Mutex<preferences::PreferencesStore>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if std::env::args().nth(1).as_deref() == Some("--clear-saved-credentials") {
        std::process::exit(if vault::clear_installed().is_ok() {
            0
        } else {
            1
        });
    }
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let mut context = tauri::generate_context!();
    // The main window is built in setup so native popup creation can be restricted.
    for window in &mut context.config_mut().app.windows {
        if window.label == "main" {
            window.create = false;
        }
    }
    let builder = tauri::Builder::default();
    #[cfg(windows)]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    builder
        .manage(terminal::TerminalManager::default())
        .manage(tunnels::Tunnels::default())
        .manage(updates::Updates::default())
        .manage(document::OutputCopies::default())
        .on_window_event(|window, event| {
            if window.label() == "main" && matches!(event, tauri::WindowEvent::Destroyed) {
                window.state::<terminal::TerminalManager>().close_all();
                window.state::<tunnels::Tunnels>().stop_all();
                window.state::<ssh::SshManager>().close_all();
                for (label, popup) in window.app_handle().webview_windows() {
                    if label.starts_with("terminal-popout-") {
                        let _ = popup.destroy();
                    }
                }
            }
        })
        .setup(|app| {
            let root = app_data::directory(app.handle()).map_err(std::io::Error::other)?;
            vault::set_portable_namespace(
                std::env::current_exe()
                    .ok()
                    .and_then(|p| app_data::portable_root(&p)),
            );
            let path = root.join("sessions.json");
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let store = SessionStore::load(path)?;
            app.manage(ssh::SshManager::new(root.join("known-hosts.json")));
            app.manage(AppState {
                sessions: Mutex::new(store),
                launch_session: Mutex::new(shortcut::launch_session()),
                preferences: Mutex::new(preferences::PreferencesStore::new(
                    root.join("preferences.json"),
                )),
            });
            let handle = app.handle().clone();
            let config = app
                .config()
                .app
                .windows
                .iter()
                .find(|w| w.label == "main")
                .ok_or("missing main window config")?;
            let mut builder = tauri::WebviewWindowBuilder::from_config(app.handle(), config)?
                .on_new_window(move |url, features| {
                    use tauri::webview::NewWindowResponse;
                    if url.as_str() != "about:blank" {
                        return NewWindowResponse::Deny;
                    }
                    let label = format!("terminal-popout-{}", uuid::Uuid::new_v4());
                    match tauri::WebviewWindowBuilder::new(
                        &handle,
                        label,
                        tauri::WebviewUrl::External(url),
                    )
                    .window_features(features)
                    .title("TermiX")
                    .on_navigation(|url| url.as_str() == "about:blank")
                    .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
                    .build()
                    {
                        Ok(window) => NewWindowResponse::Create { window },
                        Err(_) => NewWindowResponse::Deny,
                    }
                });
            if let Some(portable) = std::env::current_exe()
                .ok()
                .and_then(|p| app_data::portable_root(&p))
            {
                builder = builder.data_directory(portable.join("data/webview"));
            }
            let window = builder.build()?;
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(3));
                let _ = window.show();
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::desktop::open_project_link,
            commands::desktop::ui_ready,
            commands::desktop::set_title_bar_appearance,
            commands::desktop::read_terminal_clipboard,
            commands::desktop::write_terminal_clipboard,
            commands::snippets::get_snippets,
            commands::snippets::save_snippets,
            commands::snippets::pick_snippet_import,
            commands::snippets::import_snippets,
            commands::snippets::export_snippets,
            commands::editors::editor_external_state,
            commands::editors::editor_recovery_copies,
            commands::editors::editor_discard_recovery,
            commands::sftp::sftp_file_action,
            commands::sftp::sftp_start_delete,
            commands::sessions::list_sessions,
            commands::sessions::save_session,
            commands::sessions::delete_session,
            commands::sessions::get_catalog,
            commands::sessions::reload_catalog,
            commands::sessions::save_folder,
            commands::sessions::delete_folder,
            commands::sessions::touch_session,
            commands::sessions::pick_session_import,
            commands::sessions::import_sessions,
            commands::sessions::parse_session_import,
            commands::sessions::normalize_session_address,
            commands::sessions::export_sessions,
            commands::editors::choose_editor,
            commands::editors::detect_editor,
            commands::terminal::terminal_profiles,
            commands::sessions::open_rdp_session,
            commands::sessions::create_session_shortcut,
            commands::sessions::take_launch_session,
            commands::sessions::ping_session,
            commands::terminal::open_terminal,
            commands::terminal::read_terminal,
            commands::terminal::write_terminal,
            commands::terminal::resize_terminal,
            commands::terminal::close_terminal,
            commands::preferences::get_workspace,
            commands::preferences::save_workspace,
            commands::preferences::get_preferences,
            commands::preferences::save_preferences,
            commands::editors::editor_open,
            commands::editors::editor_pick_local,
            commands::editors::editor_save,
            commands::editors::editor_reload,
            commands::editors::editor_close,
            commands::editors::editor_external,
            commands::editors::editor_terminal_output,
            commands::editors::editor_reload_external,
            commands::sftp::sftp_mkdir,
            commands::sftp::sftp_list,
            commands::sftp::sftp_terminal_directory,
            commands::sftp::sftp_local_open,
            commands::sftp::sftp_local_list,
            commands::sftp::sftp_local_upload,
            commands::sftp::sftp_dropped_upload,
            commands::ssh::ssh_monitor,
            commands::ssh::tunnel_start,
            commands::ssh::tunnel_list,
            commands::ssh::tunnel_stop,
            commands::sftp::sftp_upload,
            commands::sftp::sftp_upload_folder,
            commands::sftp::sftp_download,
            commands::sftp::sftp_progress,
            commands::sftp::sftp_queue,
            commands::updates::update_check,
            commands::updates::update_progress,
            commands::updates::update_download,
            commands::updates::update_cancel,
            commands::updates::update_install,
            commands::updates::update_notify,
            commands::sftp::sftp_cancel,
            commands::sftp::sftp_pause_transfer,
            commands::sftp::sftp_resolve_upload_conflict,
            commands::ssh::ssh_probe,
            commands::ssh::ssh_cancel,
            commands::ssh::ssh_open,
            commands::ssh::ssh_maintenance_entries,
            commands::ssh::ssh_remove_maintenance_entry,
            commands::ssh::ssh_forget_password
        ])
        .build(context)
        .expect("error while building TermiX")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                app.state::<document::OutputCopies>().clear();
            }
        });
}
