use tauri::State;
use ynetconsole_core::{Credential, CredentialInput};

use crate::error::CommandResult;
use crate::state::AppState;

#[tauri::command]
pub async fn credential_create(
    state: State<'_, AppState>,
    input: CredentialInput,
) -> CommandResult<Credential> {
    Ok(state.manager()?.create_credential(input).await?)
}

#[tauri::command]
pub async fn credential_update(
    state: State<'_, AppState>,
    id: String,
    input: CredentialInput,
) -> CommandResult<Credential> {
    Ok(state.manager()?.update_credential(&id, input).await?)
}

#[tauri::command]
pub async fn credential_delete(state: State<'_, AppState>, id: String) -> CommandResult<()> {
    Ok(state.manager()?.delete_credential(&id).await?)
}
