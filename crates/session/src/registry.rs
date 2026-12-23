//! Entrada única do aplicativo: abre, alimenta e encerra sessões.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use thiserror::Error;
use tokio::sync::{Notify, Semaphore, mpsc, oneshot, watch};
use ynetconsole_core::{Secret, pick, tr};
use ynetconsole_manager::{Manager, ManagerError};
use ynetconsole_transport::{HostKey, TerminalSize};

use crate::Sink;
use crate::actor::{self, Actor};

pub const MAX_SESSIONS: usize = 100;
/// Conexões sendo abertas ao mesmo tempo.
const MAX_HANDSHAKES: usize = 8;
/// Bytes entregues e ainda não confirmados pelo terminal antes de parar de ler.
const WINDOW: usize = 512 * 1024;
/// Maior bloco aceito do teclado ou da área de transferência por chamada.
const MAX_INPUT: usize = 1024 * 1024;

#[derive(Debug, Error)]
pub enum SessionError {
    #[error(transparent)]
    Manager(#[from] ManagerError),
    #[error("{}", tr!("Limite de {MAX_SESSIONS} sessões abertas atingido", "Limit of {MAX_SESSIONS} open sessions reached"))]
    Limit,
    #[error("{}", pick("Sessão encerrada", "Session closed"))]
    Gone,
    #[error(
        "{}",
        pick(
            "Texto grande demais para enviar de uma vez",
            "Text too large to send at once"
        )
    )]
    TooLarge,
    #[error("{}", pick("Tamanho de terminal inválido", "Invalid terminal size"))]
    Size,
}

/// Resposta do usuário a uma pergunta da sessão.
#[derive(Debug)]
pub enum Answer {
    HostKey(bool),
    Input(Option<Vec<Secret>>),
}

pub(crate) enum Pending {
    HostKey {
        host: String,
        port: u16,
        key: HostKey,
        reply: oneshot::Sender<bool>,
    },
    Input(oneshot::Sender<Option<Vec<Secret>>>),
}

/// Controle de fluxo: quanto foi entregue ao terminal e ainda não confirmado.
#[derive(Default)]
pub(crate) struct Credit {
    pending: AtomicUsize,
    pub(crate) freed: Notify,
}

impl Credit {
    pub(crate) fn available(&self) -> bool {
        self.pending.load(Ordering::Acquire) < WINDOW
    }

    pub(crate) fn spend(&self, bytes: usize) {
        self.pending.fetch_add(bytes, Ordering::AcqRel);
    }

    pub(crate) fn reset(&self) {
        self.pending.store(0, Ordering::Release);
    }

    fn refund(&self, bytes: usize) {
        // Laço próprio: `fetch_update` mudou de nome entre versões do Rust.
        let mut current = self.pending.load(Ordering::Acquire);
        while let Err(actual) = self.pending.compare_exchange_weak(
            current,
            current.saturating_sub(bytes),
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            current = actual;
        }
        // `notify_one` guarda o aviso caso a tarefa ainda não esteja esperando.
        self.freed.notify_one();
    }
}

/// Parte da sessão que o registro e a tarefa compartilham.
#[derive(Default)]
pub(crate) struct Shared {
    pub(crate) credit: Credit,
    questions: Mutex<HashMap<u32, Pending>>,
    next_question: AtomicU32,
}

impl Shared {
    fn questions(&self) -> MutexGuard<'_, HashMap<u32, Pending>> {
        self.questions.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn ask(&self, pending: Pending) -> u32 {
        let id = self.next_question.fetch_add(1, Ordering::Relaxed);
        self.questions().insert(id, pending);
        id
    }

    pub(crate) fn drop_questions(&self) {
        self.questions().clear();
    }
}

struct Handle {
    input: mpsc::Sender<Vec<u8>>,
    size: watch::Sender<TerminalSize>,
    /// Descartado com o `Handle`: é o que manda a tarefa parar.
    _stop: oneshot::Sender<()>,
    shared: Arc<Shared>,
}

#[derive(Default)]
struct Table {
    sessions: Mutex<HashMap<u32, Handle>>,
    next_id: AtomicU32,
}

impl Table {
    fn lock(&self) -> MutexGuard<'_, HashMap<u32, Handle>> {
        self.sessions.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub struct Sessions {
    manager: Arc<Manager>,
    table: Arc<Table>,
    handshakes: Arc<Semaphore>,
}

fn size(cols: u16, rows: u16) -> Result<TerminalSize, SessionError> {
    if (1..=1000).contains(&cols) && (1..=1000).contains(&rows) {
        Ok(TerminalSize { cols, rows })
    } else {
        Err(SessionError::Size)
    }
}

impl Sessions {
    pub fn new(manager: Arc<Manager>) -> Self {
        Self {
            manager,
            table: Arc::default(),
            handshakes: Arc::new(Semaphore::new(MAX_HANDSHAKES)),
        }
    }

    pub fn count(&self) -> usize {
        self.table.lock().len()
    }

    /// Abre uma sessão para o dispositivo. A conexão segue em segundo plano e
    /// o resultado chega pelo `sink`. Precisa de um runtime Tokio.
    pub async fn open(
        &self,
        device_id: &str,
        cols: u16,
        rows: u16,
        sink: Arc<dyn Sink>,
    ) -> Result<u32, SessionError> {
        let size = size(cols, rows)?;
        // Falha cedo (dispositivo ou cofre) antes de criar a aba.
        let spec = self.manager.connection_spec(device_id).await?;
        let auto_reconnect = self.manager.settings().await?.auto_reconnect;

        let (input_tx, input_rx) = mpsc::channel(64);
        let (size_tx, size_rx) = watch::channel(size);
        let (stop_tx, stop_rx) = oneshot::channel();
        let shared = Arc::new(Shared::default());

        let id = {
            let mut sessions = self.table.lock();
            if sessions.len() >= MAX_SESSIONS {
                return Err(SessionError::Limit);
            }
            let id = self.table.next_id.fetch_add(1, Ordering::Relaxed) + 1;
            sessions.insert(
                id,
                Handle {
                    input: input_tx,
                    size: size_tx,
                    _stop: stop_tx,
                    shared: Arc::clone(&shared),
                },
            );
            id
        };

        let actor = Actor {
            manager: Arc::clone(&self.manager),
            handshakes: Arc::clone(&self.handshakes),
            device_id: device_id.to_owned(),
            auto_reconnect,
            sink,
            shared,
            input: input_rx,
            size: size_rx,
        };
        let table = Arc::clone(&self.table);
        tokio::spawn(async move {
            actor::run(actor, spec, stop_rx).await;
            table.lock().remove(&id);
        });
        Ok(id)
    }

    /// Envia o que o usuário digitou. Antes de conectar, é descartado.
    pub async fn send(&self, id: u32, data: Vec<u8>) -> Result<(), SessionError> {
        if data.len() > MAX_INPUT {
            return Err(SessionError::TooLarge);
        }
        let input = self.table.lock().get(&id).map(|h| h.input.clone());
        match input {
            Some(input) => input.send(data).await.map_err(|_| SessionError::Gone),
            None => Err(SessionError::Gone),
        }
    }

    pub fn resize(&self, id: u32, cols: u16, rows: u16) -> Result<(), SessionError> {
        let size = size(cols, rows)?;
        let sessions = self.table.lock();
        let handle = sessions.get(&id).ok_or(SessionError::Gone)?;
        handle.size.send_if_modified(|current| {
            let changed = *current != size;
            *current = size;
            changed
        });
        Ok(())
    }

    /// O terminal processou `bytes` da saída.
    pub fn ack(&self, id: u32, bytes: usize) {
        if let Some(handle) = self.table.lock().get(&id) {
            handle.shared.credit.refund(bytes);
        }
    }

    pub async fn answer(&self, id: u32, question: u32, answer: Answer) -> Result<(), SessionError> {
        let shared = self
            .table
            .lock()
            .get(&id)
            .map(|h| Arc::clone(&h.shared))
            .ok_or(SessionError::Gone)?;
        let pending = shared.questions().remove(&question);
        match (pending, answer) {
            (
                Some(Pending::HostKey {
                    host,
                    port,
                    key,
                    reply,
                }),
                Answer::HostKey(trust),
            ) => {
                // Grava antes de liberar: se falhar, a conexão é cancelada.
                if trust {
                    self.manager
                        .trust_host(&host, port, &key.algorithm, &key.openssh, &key.fingerprint)
                        .await?;
                }
                let _ = reply.send(trust);
                Ok(())
            }
            (Some(Pending::Input(reply)), Answer::Input(values)) => {
                let _ = reply.send(values);
                Ok(())
            }
            _ => Err(SessionError::Gone),
        }
    }

    /// Encerra a sessão. Encerrar de novo não é erro.
    pub fn close(&self, id: u32) {
        self.table.lock().remove(&id);
    }

    pub fn close_all(&self) {
        self.table.lock().clear();
    }
}
