use serde::Serialize;
use tauri::State;
use ynetconsole_core::{Settings, english, set_language};

use crate::error::CommandResult;
use crate::state::{AppState, RestoreNotice, system_language};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: &'static str,
    data_dir: String,
    log_dir: String,
    vault: Option<&'static str>,
    startup_error: Option<String>,
    restore_notice: Option<RestoreNotice>,
    restore_pending: bool,
    /// Idioma do sistema, usado quando a preferência é automática.
    system_language: &'static str,
}

#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> AppInfo {
    let system = system_language();
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        data_dir: state.data_dir.display().to_string(),
        log_dir: state.log_dir.display().to_string(),
        vault: state.manager().ok().map(|m| m.vault_description()),
        startup_error: state.startup_error().map(str::to_owned),
        restore_notice: state.restore_notice.clone(),
        restore_pending: ynetconsole_db::backup::has_pending(&state.database_path()),
        system_language: if system.to_ascii_lowercase().starts_with("pt") {
            "pt"
        } else {
            "en"
        },
    }
}

#[tauri::command]
pub async fn settings_get(state: State<'_, AppState>) -> CommandResult<Settings> {
    Ok(state.manager()?.settings().await?)
}

#[tauri::command]
pub async fn settings_save(
    state: State<'_, AppState>,
    settings: Settings,
) -> CommandResult<Settings> {
    let saved = state.manager()?.save_settings(settings).await?;
    set_language(saved.language, &system_language());
    tracing::debug!(english = english(), "idioma aplicado");
    Ok(saved)
}
