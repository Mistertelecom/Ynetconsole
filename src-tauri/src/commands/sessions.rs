use std::sync::Arc;

use serde::Deserialize;
use tauri::State;
use tauri::ipc::{Channel, InvokeBody, InvokeResponseBody, Request};
use ynetconsole_core::{Secret, pick};
use ynetconsole_session::{Answer, SessionEvent, Sink};

use crate::error::{CommandError, CommandResult};
use crate::state::AppState;

struct ChannelSink {
    data: Channel<InvokeResponseBody>,
    events: Channel<SessionEvent>,
}

// Falha de envio significa que o WebView já foi embora: não há quem avisar.
impl Sink for ChannelSink {
    fn data(&self, bytes: Vec<u8>) {
        if let Err(error) = self.data.send(InvokeResponseBody::Raw(bytes)) {
            tracing::debug!(%error, "saída não entregue");
        }
    }

    fn event(&self, event: SessionEvent) {
        if let Err(error) = self.events.send(event) {
            tracing::debug!(%error, "evento não entregue");
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum AnswerInput {
    HostKey { trust: bool },
    Input { values: Option<Vec<Secret>> },
}

#[tauri::command]
pub async fn session_open(
    state: State<'_, AppState>,
    device_id: String,
    cols: u16,
    rows: u16,
    on_data: Channel<InvokeResponseBody>,
    on_event: Channel<SessionEvent>,
) -> CommandResult<u32> {
    let sink = Arc::new(ChannelSink {
        data: on_data,
        events: on_event,
    });
    Ok(state.sessions()?.open(&device_id, cols, rows, sink).await?)
}

/// Teclado: os bytes vêm crus no corpo, o id no cabeçalho.
#[tauri::command]
pub async fn session_input(state: State<'_, AppState>, request: Request<'_>) -> CommandResult<()> {
    let id = request
        .headers()
        .get("x-session-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| {
            CommandError::invalid(pick("Sessão não informada", "Session not provided"))
        })?;
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(CommandError::invalid(pick(
            "Corpo inválido",
            "Invalid body",
        )));
    };
    Ok(state.sessions()?.send(id, bytes.clone()).await?)
}

#[tauri::command]
pub fn session_resize(
    state: State<'_, AppState>,
    id: u32,
    cols: u16,
    rows: u16,
) -> CommandResult<()> {
    Ok(state.sessions()?.resize(id, cols, rows)?)
}

#[tauri::command]
pub fn session_ack(state: State<'_, AppState>, id: u32, bytes: usize) -> CommandResult<()> {
    state.sessions()?.ack(id, bytes);
    Ok(())
}

#[tauri::command]
pub async fn session_answer(
    state: State<'_, AppState>,
    id: u32,
    question: u32,
    answer: AnswerInput,
) -> CommandResult<()> {
    let answer = match answer {
        AnswerInput::HostKey { trust } => Answer::HostKey(trust),
        AnswerInput::Input { values } => Answer::Input(values),
    };
    Ok(state.sessions()?.answer(id, question, answer).await?)
}

#[tauri::command]
pub fn session_close(state: State<'_, AppState>, id: u32) -> CommandResult<()> {
    state.sessions()?.close(id);
    Ok(())
}

/// A interface foi recarregada: as sessões antigas não têm mais tela.
#[tauri::command]
pub fn session_close_all(state: State<'_, AppState>) {
    if let Ok(sessions) = state.sessions() {
        sessions.close_all();
    }
}
