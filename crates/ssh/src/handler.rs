//! Handler do cliente `russh`: confere a chave do servidor e anota por que a conexão caiu.

use std::sync::{Arc, Mutex};

use russh::client::{DisconnectReason, Handler};
use russh::keys::{HashAlg, PublicKey, PublicKeyOrCertificate};
use ynetconsole_core::{pick, tr};
use ynetconsole_transport::{Asker, ConnectError, HostKey};

use crate::ask;
use crate::clock::Clock;
use crate::error::{HandlerError, lost_message};

/// Motivo da queda, preenchido pelo handler e lido pela tarefa de leitura.
pub(crate) type LostReason = Arc<Mutex<Option<String>>>;

pub(crate) struct ClientHandler {
    pub(crate) host: String,
    pub(crate) port: u16,
    pub(crate) known: Option<PublicKey>,
    pub(crate) strict: bool,
    pub(crate) asker: Asker,
    pub(crate) clock: Arc<Clock>,
    pub(crate) lost: LostReason,
}

/// `SHA256:...` da chave.
pub(crate) fn fingerprint(key: &PublicKey) -> String {
    key.fingerprint(HashAlg::Sha256).to_string()
}

/// Linha `algoritmo base64`, sem comentário.
fn openssh_line(key: &PublicKey) -> Option<String> {
    let line = key.to_openssh().ok()?;
    let mut parts = line.split_whitespace();
    Some(format!("{} {}", parts.next()?, parts.next()?))
}

impl ClientHandler {
    async fn decide(&self, presented: &PublicKey) -> Result<(), ConnectError> {
        if let Some(known) = &self.known {
            return if known.key_data() == presented.key_data() {
                Ok(())
            } else {
                Err(ConnectError::HostKeyChanged {
                    expected: fingerprint(known),
                    presented: fingerprint(presented),
                })
            };
        }
        if self.strict {
            return Err(ConnectError::HostKeyUnknown);
        }
        let openssh = openssh_line(presented).ok_or_else(|| {
            ConnectError::Protocol(
                pick(
                    "não foi possível ler a chave apresentada pelo servidor",
                    "could not read the key presented by the server",
                )
                .into(),
            )
        })?;
        let key = HostKey {
            algorithm: presented.algorithm().to_string(),
            fingerprint: fingerprint(presented),
            openssh,
        };
        if ask::confirm_host_key(&self.asker, &self.clock, &self.host, self.port, key).await {
            Ok(())
        } else {
            Err(ConnectError::Cancelled)
        }
    }
}

impl Handler for ClientHandler {
    type Error = HandlerError;

    async fn check_server_key(
        &mut self,
        server_public_key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let PublicKeyOrCertificate::PublicKey { key, .. } = server_public_key else {
            return Err(HandlerError::Connect(ConnectError::Protocol(
                pick(
                    "o servidor apresentou um certificado, que não é suportado",
                    "the server presented a certificate, which is not supported",
                )
                .into(),
            )));
        };
        // Nunca devolve `Ok(true)` sem passar pela decisão acima.
        self.decide(key).await.map_err(HandlerError::Connect)?;
        Ok(true)
    }

    async fn disconnected(
        &mut self,
        reason: DisconnectReason<Self::Error>,
    ) -> Result<(), Self::Error> {
        let text = match &reason {
            DisconnectReason::ReceivedDisconnect(info) => {
                if info.message.trim().is_empty() {
                    pick(
                        "o equipamento encerrou a conexão",
                        "the device closed the connection",
                    )
                    .to_owned()
                } else {
                    tr!(
                        "o equipamento encerrou a conexão: {reason}",
                        "the device closed the connection: {reason}",
                        reason = info.message.trim()
                    )
                }
            }
            DisconnectReason::Error(HandlerError::Russh(error)) => lost_message(error),
            DisconnectReason::Error(HandlerError::Connect(_)) => pick(
                "a conexão foi interrompida",
                "the connection was interrupted",
            )
            .to_owned(),
        };
        if let Ok(mut lost) = self.lost.lock() {
            lost.get_or_insert(text);
        }
        match reason {
            DisconnectReason::ReceivedDisconnect(_) => Ok(()),
            DisconnectReason::Error(error) => Err(error),
        }
    }
}
