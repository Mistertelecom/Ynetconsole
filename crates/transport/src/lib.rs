//! Contrato entre o gerenciador de sessões e os protocolos (SSH e Telnet).
//!
//! Cada protocolo expõe uma função de conexão que devolve um [`Link`]: dois
//! canais limitados. Enquanto ninguém lê `events`, o protocolo para de ler o
//! socket e o próprio TCP segura o equipamento.

use std::path::PathBuf;
use std::time::Duration;

use thiserror::Error;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{mpsc, oneshot};
use ynetconsole_core::{Secret, pick, tr};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalSize {
    pub cols: u16,
    pub rows: u16,
}

#[derive(Debug, Clone)]
pub enum Auth {
    /// `None`: a senha não está salva e é perguntada na hora.
    Password(Option<Secret>),
    PrivateKey {
        path: PathBuf,
        passphrase: Option<Secret>,
    },
}

#[derive(Debug, Clone)]
pub struct ConnectParams {
    pub host: String,
    pub port: u16,
    /// Vazio: perguntar (SSH) ou não entrar sozinho (Telnet).
    pub username: String,
    pub auth: Auth,
    pub size: TerminalSize,
    pub terminal_type: String,
    pub connect_timeout: Duration,
    /// `None` desliga.
    pub keepalive: Option<Duration>,
    /// SSH: chave já confiada para este endereço, no formato OpenSSH.
    pub known_host_key: Option<String>,
    /// SSH: recusa endereço sem chave registrada, sem perguntar.
    pub strict_host_key: bool,
    /// SSH: aceita também algoritmos antigos.
    pub legacy_algorithms: bool,
}

/// Conexão já aberta por onde o protocolo fala: TCP ou um túnel por salto SSH.
pub trait Stream: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Stream for T {}
pub type BoxStream = Box<dyn Stream>;

/// Chave apresentada por um servidor ainda desconhecido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostKey {
    pub algorithm: String,
    /// `SHA256:...`
    pub fingerprint: String,
    /// Linha `algoritmo base64`, sem comentário.
    pub openssh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prompt {
    pub label: String,
    /// `false` para senha.
    pub echo: bool,
}

/// Pergunta que só o usuário responde. Descartar `reply` equivale a cancelar.
#[derive(Debug)]
pub enum Question {
    /// `true` confia na chave; quem responde também a grava.
    HostKey {
        /// De quem é a chave: o destino ou um dos saltos.
        host: String,
        port: u16,
        key: HostKey,
        reply: oneshot::Sender<bool>,
    },
    /// Uma resposta por item de `prompts`; `None` cancela.
    Input {
        title: String,
        instructions: String,
        prompts: Vec<Prompt>,
        reply: oneshot::Sender<Option<Vec<Secret>>>,
    },
}

pub type Asker = mpsc::Sender<Question>;

/// Do terminal para o equipamento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Data(Vec<u8>),
    Resize(TerminalSize),
}

/// Do equipamento para o terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Data(Vec<u8>),
    /// Último evento da conexão.
    Closed(CloseReason),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloseReason {
    /// O equipamento encerrou a sessão normalmente.
    Remote { exit_status: Option<u32> },
    /// A conexão caiu; o texto é mostrado ao usuário.
    Lost(String),
}

/// Conexão aberta. Descartar `commands` encerra a conexão.
#[derive(Debug)]
pub struct Link {
    pub commands: mpsc::Sender<Command>,
    pub events: mpsc::Receiver<Event>,
}

/// Capacidade sugerida para os canais de um [`Link`].
pub const LINK_BUFFER: usize = 32;

/// Falhas ao abrir a conexão. As mensagens são mostradas ao usuário.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ConnectError {
    #[error("{}", pick("Tempo esgotado ao conectar", "Timed out while connecting"))]
    Timeout,
    #[error("{}", tr!("Não foi possível conectar: {e}", "Could not connect: {e}", e = .0))]
    Unreachable(String),
    #[error(
        "{}",
        pick(
            "Usuário ou senha recusados pelo equipamento",
            "Username or password refused by the device"
        )
    )]
    AuthFailed,
    #[error("{}", tr!(
        "A chave do servidor mudou (registrada {expected}, apresentada {presented}). Pode ser outro equipamento ou alguém no meio do caminho. Se a troca foi intencional, apague a chave antiga em Ajustes.",
        "The server key changed (registered {expected}, presented {presented}). It may be a different device or someone in the middle. If the change was intentional, delete the old key in Settings.",
        expected = expected,
        presented = presented
    ))]
    HostKeyChanged { expected: String, presented: String },
    #[error(
        "{}",
        pick(
            "Chave do servidor não registrada e este dispositivo só aceita chaves conhecidas",
            "Server key not registered and this device only accepts known keys"
        )
    )]
    HostKeyUnknown,
    #[error("{}", pick("Conexão cancelada", "Connection cancelled"))]
    Cancelled,
    #[error("{}", tr!("Chave privada: {e}", "Private key: {e}", e = .0))]
    KeyFile(String),
    #[error("{}", tr!("Falha no protocolo: {e}", "Protocol failure: {e}", e = .0))]
    Protocol(String),
    /// Falha em um salto SSH do caminho, não no destino.
    #[error("{}", tr!("Salto {name}: {error}", "Jump {name}: {error}", name = name, error = error))]
    Jump {
        name: String,
        error: Box<ConnectError>,
    },
}

impl ConnectError {
    /// Diz em qual salto foi. Um cancelamento continua sendo só isso.
    pub fn at_jump(self, name: &str) -> Self {
        match self {
            Self::Cancelled => Self::Cancelled,
            error => Self::Jump {
                name: name.to_owned(),
                error: Box::new(error),
            },
        }
    }

    /// O motivo, sem o nome do salto.
    pub fn cause(&self) -> &Self {
        match self {
            Self::Jump { error, .. } => error.cause(),
            error => error,
        }
    }
}
