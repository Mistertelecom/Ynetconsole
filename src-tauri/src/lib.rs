//! Montagem do aplicativo. A lógica fica nos crates e em `commands`.

mod commands;
mod error;
mod logging;
mod state;
mod window;

use tauri::Manager as _;

pub fn run() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_opener::init())
        .on_window_event(window::confirm_close)
        .setup(|app| {
            app.manage(state::AppState::start(app.handle())?);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::system::app_info,
            commands::inventory::load_inventory,
            commands::devices::device_create,
            commands::devices::device_update,
            commands::devices::device_delete,
            commands::devices::device_duplicate,
            commands::devices::device_move,
            commands::devices::device_set_favorite,
            commands::groups::group_create,
            commands::groups::group_rename,
            commands::groups::group_move,
            commands::groups::group_delete,
            commands::credentials::credential_create,
            commands::credentials::credential_update,
            commands::credentials::credential_delete,
            commands::system::settings_get,
            commands::system::settings_save,
            commands::sessions::session_open,
            commands::sessions::session_input,
            commands::sessions::session_resize,
            commands::sessions::session_ack,
            commands::sessions::session_answer,
            commands::sessions::session_close,
            commands::sessions::session_close_all,
            commands::records::known_hosts_list,
            commands::records::known_host_forget,
            commands::records::history_list,
            commands::records::history_clear,
            commands::data::data_export,
            commands::data::data_import,
            commands::data::data_backup,
            commands::data::data_restore,
            commands::data::data_restore_cancel,
            commands::data::app_restart,
        ])
        .run(tauri::generate_context!());

    if let Err(error) = result {
        // Sem janela ainda (ex.: WebView2 ausente): o diálogo nativo é o único aviso.
        tracing::error!(%error, "o aplicativo não iniciou");
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("Ynetconsole")
            .set_description(ynetconsole_core::tr!(
                "O Ynetconsole não conseguiu iniciar.\n\n{error}",
                "Ynetconsole could not start.\n\n{error}"
            ))
            .show();
        std::process::exit(1);
    }
}
