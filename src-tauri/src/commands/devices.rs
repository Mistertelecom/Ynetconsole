use tauri::State;
use ynetconsole_core::{Device, DeviceInput};

use crate::error::CommandResult;
use crate::state::AppState;

#[tauri::command]
pub async fn device_create(
    state: State<'_, AppState>,
    input: DeviceInput,
) -> CommandResult<Device> {
    Ok(state.manager()?.create_device(input).await?)
}

#[tauri::command]
pub async fn device_update(
    state: State<'_, AppState>,
    id: String,
    input: DeviceInput,
) -> CommandResult<Device> {
    Ok(state.manager()?.update_device(&id, input).await?)
}

#[tauri::command]
pub async fn device_delete(state: State<'_, AppState>, id: String) -> CommandResult<()> {
    Ok(state.manager()?.delete_device(&id).await?)
}

#[tauri::command]
pub async fn device_duplicate(state: State<'_, AppState>, id: String) -> CommandResult<Device> {
    Ok(state.manager()?.duplicate_device(&id).await?)
}

#[tauri::command]
pub async fn device_move(
    state: State<'_, AppState>,
    id: String,
    group_id: Option<String>,
) -> CommandResult<()> {
    Ok(state
        .manager()?
        .move_device(&id, group_id.as_deref())
        .await?)
}

#[tauri::command]
pub async fn device_set_favorite(
    state: State<'_, AppState>,
    id: String,
    favorite: bool,
) -> CommandResult<()> {
    Ok(state.manager()?.set_favorite(&id, favorite).await?)
}
