//! Chaves de servidor confiadas e histórico de conexões.

use tauri::State;
use ynetconsole_manager::{HistoryEntry, KnownHost};

use crate::error::CommandResult;
use crate::state::AppState;

#[tauri::command]
pub async fn known_hosts_list(state: State<'_, AppState>) -> CommandResult<Vec<KnownHost>> {
    Ok(state.manager()?.known_hosts().await?)
}

#[tauri::command]
pub async fn known_host_forget(
    state: State<'_, AppState>,
    host: String,
    port: u16,
) -> CommandResult<()> {
    Ok(state.manager()?.forget_host(&host, port).await?)
}

#[tauri::command]
pub async fn history_list(state: State<'_, AppState>) -> CommandResult<Vec<HistoryEntry>> {
    Ok(state.manager()?.history().await?)
}

#[tauri::command]
pub async fn history_clear(state: State<'_, AppState>) -> CommandResult<()> {
    Ok(state.manager()?.clear_history().await?)
}
