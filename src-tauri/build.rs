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
];

fn main() {
    let attributes = tauri_build::Attributes::new()
        .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS));
    if let Err(error) = tauri_build::try_build(attributes) {
        panic!("tauri-build falhou: {error:#}");
    }
}
