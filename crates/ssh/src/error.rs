//! Tradução dos erros do `russh` e do sistema para mensagens em português ou inglês.

use std::io;

use russh::AlgorithmKind;
use ynetconsole_core::{pick, tr};
use ynetconsole_transport::ConnectError;

/// Erro interno do handler do cliente: ou um erro do `russh`, ou o motivo
/// específico (chave do servidor, cancelamento) que o `connect` devolve como está.
#[derive(Debug)]
pub(crate) enum HandlerError {
    Russh(russh::Error),
    Connect(ConnectError),
}

impl From<russh::Error> for HandlerError {
    fn from(error: russh::Error) -> Self {
        Self::Russh(error)
    }
}

impl From<HandlerError> for ConnectError {
    fn from(error: HandlerError) -> Self {
        match error {
            HandlerError::Connect(error) => error,
            HandlerError::Russh(error) => negotiation_error(&error),
        }
    }
}

fn kind_name(kind: &AlgorithmKind) -> &'static str {
    match kind {
        AlgorithmKind::Kex => pick("troca de chaves", "key exchange"),
        AlgorithmKind::Key => pick("chave do servidor", "server key"),
        AlgorithmKind::Cipher => pick("cifra", "cipher"),
        AlgorithmKind::Compression => pick("compressão", "compression"),
        AlgorithmKind::Mac => "MAC",
    }
}

/// Erro durante o handshake ou a autenticação.
pub(crate) fn negotiation_error(error: &russh::Error) -> ConnectError {
    use russh::Error as E;
    match error {
        E::NoCommonAlgo { kind, theirs, .. } => ConnectError::Protocol(tr!(
            "nenhum algoritmo de {kind} em comum com o equipamento (ele oferece: {theirs}). Se o equipamento for antigo, ative os algoritmos legados",
            "no {kind} algorithm in common with the device (it offers: {theirs}). If the device is old, enable the legacy algorithms",
            kind = kind_name(kind),
            theirs = theirs.join(", ")
        )),
        E::IO(error) => io_error(error),
        E::HUP | E::Disconnect | E::SendError | E::RecvError => ConnectError::Protocol(
            pick(
                "o equipamento encerrou a conexão durante a negociação",
                "the device closed the connection during negotiation",
            )
            .to_owned(),
        ),
        E::ConnectionTimeout | E::InactivityTimeout | E::KeepaliveTimeout => ConnectError::Timeout,
        E::Version => ConnectError::Protocol(
            pick(
                "o equipamento não respondeu como um servidor SSH (versão do protocolo inválida)",
                "the device did not answer as an SSH server (invalid protocol version)",
            )
            .to_owned(),
        ),
        E::WrongServerSig => ConnectError::Protocol(
            pick(
                "assinatura inválida na chave do servidor",
                "invalid signature on the server key",
            )
            .to_owned(),
        ),
        E::UnknownKey => ConnectError::Protocol(
            pick("chave do servidor recusada", "server key refused").to_owned(),
        ),
        E::NoAuthMethod | E::UnsupportedAuthMethod => ConnectError::Protocol(
            pick(
                "o equipamento não oferece um método de autenticação compatível",
                "the device offers no compatible authentication method",
            )
            .to_owned(),
        ),
        other => ConnectError::Protocol(tr!(
            "falha na negociação SSH ({other})",
            "SSH negotiation failed ({other})"
        )),
    }
}

/// Erro de E/S ao abrir ou durante a conexão.
pub(crate) fn io_error(error: &io::Error) -> ConnectError {
    use io::ErrorKind as K;
    match error.kind() {
        K::TimedOut => ConnectError::Timeout,
        K::ConnectionRefused => {
            ConnectError::Unreachable(pick("conexão recusada", "connection refused").to_owned())
        }
        K::ConnectionReset | K::ConnectionAborted | K::UnexpectedEof | K::BrokenPipe => {
            ConnectError::Protocol(
                pick(
                    "o equipamento encerrou a conexão durante a negociação",
                    "the device closed the connection during negotiation",
                )
                .into(),
            )
        }
        K::HostUnreachable | K::NetworkUnreachable => ConnectError::Unreachable(
            pick("equipamento inalcançável", "device unreachable").to_owned(),
        ),
        K::PermissionDenied => ConnectError::Unreachable(
            pick(
                "acesso à rede negado pelo sistema",
                "network access denied by the system",
            )
            .to_owned(),
        ),
        _ => ConnectError::Unreachable(error.to_string()),
    }
}

/// Texto para o motivo de uma queda de sessão já estabelecida.
pub(crate) fn lost_message(error: &russh::Error) -> String {
    use russh::Error as E;
    match error {
        E::KeepaliveTimeout => pick(
            "o equipamento parou de responder (keepalive sem resposta)",
            "the device stopped responding (keepalive unanswered)",
        )
        .to_owned(),
        E::InactivityTimeout | E::ConnectionTimeout => pick(
            "a conexão expirou por inatividade",
            "the connection timed out from inactivity",
        )
        .to_owned(),
        E::HUP | E::Disconnect => pick(
            "o equipamento encerrou a conexão",
            "the device closed the connection",
        )
        .to_owned(),
        E::IO(error) => match error.kind() {
            io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted => pick(
                "a conexão foi reiniciada pelo equipamento ou pela rede",
                "the connection was reset by the device or the network",
            )
            .to_owned(),
            io::ErrorKind::UnexpectedEof | io::ErrorKind::BrokenPipe => pick(
                "a conexão com o equipamento foi interrompida",
                "the connection to the device was interrupted",
            )
            .to_owned(),
            io::ErrorKind::TimedOut => pick(
                "a conexão com o equipamento expirou",
                "the connection to the device timed out",
            )
            .to_owned(),
            _ => tr!("erro de rede: {error}", "network error: {error}"),
        },
        E::DecryptionError | E::PacketAuth => pick(
            "a conexão foi interrompida por erro de integridade dos dados",
            "the connection was interrupted by a data integrity error",
        )
        .to_owned(),
        other => tr!(
            "a conexão foi interrompida ({other})",
            "the connection was interrupted ({other})"
        ),
    }
}
