use serde::Serialize;
use tauri::State;
use ynetconsole_core::Settings;

use crate::error::CommandResult;
use crate::state::{AppState, RestoreNotice};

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
}

#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        data_dir: state.data_dir.display().to_string(),
        log_dir: state.log_dir.display().to_string(),
        vault: state.manager().ok().map(|m| m.vault_description()),
        startup_error: state.startup_error().map(str::to_owned),
        restore_notice: state.restore_notice.clone(),
        restore_pending: ynetconsole_db::backup::has_pending(&state.database_path()),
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
    Ok(state.manager()?.save_settings(settings).await?)
}
