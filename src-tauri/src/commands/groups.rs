use tauri::State;
use ynetconsole_core::Group;

use crate::error::CommandResult;
use crate::state::AppState;

#[tauri::command]
pub async fn group_create(
    state: State<'_, AppState>,
    name: String,
    parent_id: Option<String>,
) -> CommandResult<Group> {
    Ok(state.manager()?.create_group(&name, parent_id).await?)
}

#[tauri::command]
pub async fn group_rename(
    state: State<'_, AppState>,
    id: String,
    name: String,
) -> CommandResult<()> {
    Ok(state.manager()?.rename_group(&id, &name).await?)
}

#[tauri::command]
pub async fn group_move(
    state: State<'_, AppState>,
    id: String,
    parent_id: Option<String>,
) -> CommandResult<()> {
    Ok(state.manager()?.move_group(&id, parent_id).await?)
}

#[tauri::command]
pub async fn group_delete(state: State<'_, AppState>, id: String) -> CommandResult<()> {
    Ok(state.manager()?.delete_group(&id).await?)
}
