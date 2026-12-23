//! Tradução dos erros do `russh` e do sistema para mensagens em pt-BR.

use std::io;

use russh::AlgorithmKind;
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
        AlgorithmKind::Kex => "troca de chaves",
        AlgorithmKind::Key => "chave do servidor",
        AlgorithmKind::Cipher => "cifra",
        AlgorithmKind::Compression => "compressão",
        AlgorithmKind::Mac => "MAC",
    }
}

/// Erro durante o handshake ou a autenticação.
pub(crate) fn negotiation_error(error: &russh::Error) -> ConnectError {
    use russh::Error as E;
    match error {
        E::NoCommonAlgo { kind, theirs, .. } => ConnectError::Protocol(format!(
            "nenhum algoritmo de {} em comum com o equipamento (ele oferece: {}). \
             Se o equipamento for antigo, ative os algoritmos legados",
            kind_name(kind),
            theirs.join(", ")
        )),
        E::IO(error) => io_error(error),
        E::HUP | E::Disconnect | E::SendError | E::RecvError => ConnectError::Protocol(
            "o equipamento encerrou a conexão durante a negociação".to_owned(),
        ),
        E::ConnectionTimeout | E::InactivityTimeout | E::KeepaliveTimeout => ConnectError::Timeout,
        E::Version => ConnectError::Protocol(
            "o equipamento não respondeu como um servidor SSH (versão do protocolo inválida)"
                .to_owned(),
        ),
        E::WrongServerSig => {
            ConnectError::Protocol("assinatura inválida na chave do servidor".to_owned())
        }
        E::UnknownKey => ConnectError::Protocol("chave do servidor recusada".to_owned()),
        E::NoAuthMethod | E::UnsupportedAuthMethod => ConnectError::Protocol(
            "o equipamento não oferece um método de autenticação compatível".to_owned(),
        ),
        other => ConnectError::Protocol(format!("falha na negociação SSH ({other})")),
    }
}

/// Erro de E/S ao abrir ou durante a conexão.
pub(crate) fn io_error(error: &io::Error) -> ConnectError {
    use io::ErrorKind as K;
    match error.kind() {
        K::TimedOut => ConnectError::Timeout,
        K::ConnectionRefused => ConnectError::Unreachable("conexão recusada".to_owned()),
        K::ConnectionReset | K::ConnectionAborted | K::UnexpectedEof | K::BrokenPipe => {
            ConnectError::Protocol("o equipamento encerrou a conexão durante a negociação".into())
        }
        K::HostUnreachable | K::NetworkUnreachable => {
            ConnectError::Unreachable("equipamento inalcançável".to_owned())
        }
        K::PermissionDenied => {
            ConnectError::Unreachable("acesso à rede negado pelo sistema".to_owned())
        }
        _ => ConnectError::Unreachable(error.to_string()),
    }
}

/// Texto para o motivo de uma queda de sessão já estabelecida.
pub(crate) fn lost_message(error: &russh::Error) -> String {
    use russh::Error as E;
    match error {
        E::KeepaliveTimeout => {
            "o equipamento parou de responder (keepalive sem resposta)".to_owned()
        }
        E::InactivityTimeout | E::ConnectionTimeout => {
            "a conexão expirou por inatividade".to_owned()
        }
        E::HUP | E::Disconnect => "o equipamento encerrou a conexão".to_owned(),
        E::IO(error) => match error.kind() {
            io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted => {
                "a conexão foi reiniciada pelo equipamento ou pela rede".to_owned()
            }
            io::ErrorKind::UnexpectedEof | io::ErrorKind::BrokenPipe => {
                "a conexão com o equipamento foi interrompida".to_owned()
            }
            io::ErrorKind::TimedOut => "a conexão com o equipamento expirou".to_owned(),
            _ => format!("erro de rede: {error}"),
        },
        E::DecryptionError | E::PacketAuth => {
            "a conexão foi interrompida por erro de integridade dos dados".to_owned()
        }
        other => format!("a conexão foi interrompida ({other})"),
    }
}
