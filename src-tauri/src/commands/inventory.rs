use tauri::State;
use ynetconsole_manager::Inventory;

use crate::error::CommandResult;
use crate::state::AppState;

#[tauri::command]
pub async fn load_inventory(state: State<'_, AppState>) -> CommandResult<Inventory> {
    Ok(state.manager()?.inventory().await?)
}
