//! Tarefas que ligam o canal SSH ao [`Link`]: uma lê, outra escreve.
//!
//! Leitura e escrita são independentes para que um consumidor que parou de
//! ler `events` não impeça de enviar teclas. Enquanto `events` está cheio, a
//! tarefa de leitura não tira nada do canal do `russh`, a janela SSH não é
//! devolvida ao servidor e o TCP segura o equipamento: sem fila infinita.

use std::time::Duration;

use russh::client::{Handle, Msg};
use russh::{ChannelMsg, ChannelReadHalf, ChannelWriteHalf, Disconnect};
use tokio::sync::{mpsc, oneshot};
use ynetconsole_transport::{CloseReason, Command, Event, LINK_BUFFER, Link};

use ynetconsole_core::pick;

use crate::error::lost_message;
use crate::handler::{ClientHandler, LostReason};

/// Quanto esperar o `russh` explicar uma queda ou aceitar um fechamento.
const SETTLE: Duration = Duration::from_millis(1000);
/// Tamanho máximo de um bloco de saída.
const MAX_EVENT: usize = 32 * 1024;

pub(crate) fn spawn(
    handle: Handle<ClientHandler>,
    channel: russh::Channel<Msg>,
    lost: LostReason,
) -> Link {
    let (commands_tx, commands_rx) = mpsc::channel(LINK_BUFFER);
    let (events_tx, events_rx) = mpsc::channel(LINK_BUFFER);
    // Soltar o remetente avisa a outra tarefa que esta terminou.
    let (reader_done, reader_gone) = oneshot::channel::<()>();
    let (writer_done, writer_gone) = oneshot::channel::<()>();
    let (read, write) = channel.split();

    tokio::spawn(read_task(
        read,
        handle,
        events_tx,
        writer_gone,
        reader_done,
        lost,
    ));
    tokio::spawn(write_task(commands_rx, write, reader_gone, writer_done));

    Link {
        commands: commands_tx,
        events: events_rx,
    }
}

/// Estado do fim da sessão visto pelo canal.
#[derive(Default)]
struct Ending {
    exit_status: Option<u32>,
    /// O equipamento fechou o canal de forma ordenada (EOF, close ou sinal).
    orderly: bool,
}

async fn read_task(
    mut read: ChannelReadHalf,
    mut handle: Handle<ClientHandler>,
    events: mpsc::Sender<Event>,
    mut writer_gone: oneshot::Receiver<()>,
    _reader_done: oneshot::Sender<()>,
    lost: LostReason,
) {
    let mut ending = Ending::default();
    loop {
        let message = tokio::select! {
            message = read.wait() => message,
            _ = &mut writer_gone => return shutdown(read, handle).await,
        };
        match message {
            None => break,
            Some(ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. }) => {
                // O `russh` pode entregar até 1 MiB de uma vez. Em pedaços, o
                // controle de fluxo da sessão continua valendo.
                for piece in data.chunks(MAX_EVENT) {
                    // Cheio: espera aqui, sem ler mais do socket (contrapressão).
                    let sent = tokio::select! {
                        sent = events.send(Event::Data(piece.to_vec())) => sent,
                        _ = &mut writer_gone => return shutdown(read, handle).await,
                    };
                    if sent.is_err() {
                        return shutdown(read, handle).await;
                    }
                }
            }
            Some(ChannelMsg::ExitStatus { exit_status }) => ending.exit_status = Some(exit_status),
            Some(ChannelMsg::ExitSignal { .. } | ChannelMsg::Eof) => ending.orderly = true,
            Some(ChannelMsg::Close) => {
                ending.orderly = true;
                break;
            }
            Some(_) => {}
        }
    }

    let reason = if ending.exit_status.is_some() || ending.orderly {
        CloseReason::Remote {
            exit_status: ending.exit_status,
        }
    } else {
        CloseReason::Lost(lost_reason(&mut handle, &lost).await)
    };
    tokio::select! {
        _ = events.send(Event::Closed(reason)) => {}
        _ = &mut writer_gone => {}
    }
    shutdown(read, handle).await;
}

/// Por que a conexão caiu sem o canal ser fechado: o que o handler anotou,
/// ou o erro final da sessão do `russh`.
async fn lost_reason(handle: &mut Handle<ClientHandler>, lost: &LostReason) -> String {
    let result = tokio::time::timeout(SETTLE, &mut *handle).await;
    let noted = lost.lock().ok().and_then(|text| text.clone());
    if let Some(text) = noted {
        return capitalize(text);
    }
    match result {
        Ok(Err(crate::error::HandlerError::Russh(error))) => capitalize(lost_message(&error)),
        _ => pick(
            "A conexão com o equipamento foi perdida",
            "The connection to the device was lost",
        )
        .to_owned(),
    }
}

fn capitalize(mut text: String) -> String {
    if let Some(first) = text.chars().next() {
        let upper: String = first.to_uppercase().collect();
        text.replace_range(..first.len_utf8(), &upper);
    }
    text
}

/// Fecha a conexão: solta a leitura primeiro para o `russh` não ficar preso
/// esperando alguém consumir o canal.
async fn shutdown(read: ChannelReadHalf, handle: Handle<ClientHandler>) {
    drop(read);
    let _ = tokio::time::timeout(
        SETTLE,
        handle.disconnect(Disconnect::ByApplication, "", "pt"),
    )
    .await;
}

async fn write_task(
    mut commands: mpsc::Receiver<Command>,
    write: ChannelWriteHalf<Msg>,
    mut reader_gone: oneshot::Receiver<()>,
    _writer_done: oneshot::Sender<()>,
) {
    loop {
        let command = tokio::select! {
            command = commands.recv() => command,
            _ = &mut reader_gone => return,
        };
        let Some(command) = command else { break };
        let sent = tokio::select! {
            sent = send(&write, command) => sent,
            _ = &mut reader_gone => return,
        };
        if sent.is_err() {
            return;
        }
    }
    // `commands` foi descartado: encerra o canal. A tarefa de leitura percebe
    // pelo `_writer_done` solto e derruba a conexão.
    let _ = tokio::time::timeout(SETTLE, async {
        let _ = write.eof().await;
        let _ = write.close().await;
    })
    .await;
}

async fn send(write: &ChannelWriteHalf<Msg>, command: Command) -> Result<(), russh::Error> {
    match command {
        Command::Data(bytes) => write.data_bytes(bytes).await,
        Command::Resize(size) => {
            write
                .window_change(u32::from(size.cols), u32::from(size.rows), 0, 0)
                .await
        }
    }
}
