/// Cada comando próprio vira uma permissão `allow-*`, liberada em
/// `capabilities/main.json`. O que não estiver lá o WebView não chama.
const COMMANDS: &[&str] = &[
    "app_info",
    "load_inventory",
    "device_create",
    "device_update",
    "device_delete",
    "device_duplicate",
    "device_move",
    "device_set_favorite",
    "group_create",
    "group_rename",
    "group_move",
    "group_delete",
    "credential_create",
    "credential_update",
    "credential_delete",
    "settings_get",
    "settings_save",
    "session_open",
    "session_input",
    "session_resize",
    "session_ack",
    "session_answer",
    "session_close",
    "session_close_all",
    "known_hosts_list",
    "known_host_forget",
    "history_list",
    "history_clear",
    "data_export",
    "data_import",
    "data_backup",
    "data_restore",
    "data_restore_cancel",
    "app_restart",
];

fn main() {
    let attributes = tauri_build::Attributes::new()
        .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS));
    if let Err(error) = tauri_build::try_build(attributes) {
        panic!("tauri-build falhou: {error:#}");
    }
}
