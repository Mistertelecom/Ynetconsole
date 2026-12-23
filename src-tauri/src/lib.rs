//! Montagem do aplicativo. A lógica fica nos crates e em `commands`.

mod commands;
mod error;
mod logging;
mod state;

use tauri::Manager as _;

pub fn run() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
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
        ])
        .run(tauri::generate_context!());

    if let Err(error) = result {
        // Sem janela ainda (ex.: WebView2 ausente): o diálogo nativo é o único aviso.
        tracing::error!(%error, "o aplicativo não iniciou");
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("Ynetconsole")
            .set_description(format!("O Ynetconsole não conseguiu iniciar.\n\n{error}"))
            .show();
        std::process::exit(1);
    }
}
