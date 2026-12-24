//! Cliente Telnet para equipamentos de rede.
//!
//! [`connect`] abre o TCP, negocia as opções (ECHO, SGA, TTYPE, NAWS, BINARY),
//! entra sozinho quando há senha e devolve um [`Link`]. A máquina de estados
//! do protocolo fica em `protocol`, o reconhecimento dos pedidos de login em
//! `autologin` e a E/S em `link`.

mod autologin;
mod link;
mod protocol;

use std::io;
use std::net::SocketAddr;
use std::time::Duration;

use tokio::net::{TcpStream, lookup_host};
use tokio::time::timeout;
use ynetconsole_core::{pick, tr};
use ynetconsole_transport::{Asker, Auth, BoxStream, ConnectError, ConnectParams, Link};

use crate::autologin::AutoLogin;
use crate::link::describe_io;
use crate::protocol::Parser;

/// Abre uma sessão Telnet. Não usa `asker` (não há chave de servidor nem
/// pergunta interativa) e não aceita chave privada.
///
/// A entrada automática só acontece com `Auth::Password(Some(_))`.
pub async fn connect(params: ConnectParams, _asker: Asker) -> Result<Link, ConnectError> {
    connect_over(params, None).await
}

/// Como [`connect`], falando por `via` (um túnel) em vez de abrir o TCP.
pub async fn connect_over(
    params: ConnectParams,
    via: Option<BoxStream>,
) -> Result<Link, ConnectError> {
    let login = match &params.auth {
        Auth::PrivateKey { .. } => {
            return Err(ConnectError::Protocol(
                pick(
                    "Telnet não aceita chave privada; use senha ou SSH",
                    "Telnet does not accept a private key; use a password or SSH",
                )
                .into(),
            ));
        }
        Auth::Password(Some(password)) => Some(AutoLogin::new(&params.username, password.clone())),
        Auth::Password(None) => None,
    };

    let stream: BoxStream = match via {
        Some(stream) => stream,
        None => {
            let stream = within(params.connect_timeout, open(&params)).await?;
            // Telnet é interativo: cada tecla deve sair na hora.
            stream
                .set_nodelay(true)
                .map_err(|e| ConnectError::Unreachable(describe_io(&e)))?;
            Box::new(stream)
        }
    };

    let parser = Parser::new(&params.terminal_type, params.size);
    Ok(link::spawn(stream, parser, login, params.keepalive))
}

async fn open(params: &ConnectParams) -> Result<TcpStream, ConnectError> {
    let addrs: Vec<SocketAddr> = lookup_host((params.host.as_str(), params.port))
        .await
        .map_err(|_| {
            ConnectError::Unreachable(tr!(
                "não foi possível resolver {host}",
                "could not resolve {host}",
                host = params.host
            ))
        })?
        .collect();
    let mut last_error: Option<io::Error> = None;
    for addr in addrs {
        match TcpStream::connect(addr).await {
            Ok(stream) => return Ok(stream),
            Err(e) => last_error = Some(e),
        }
    }
    Err(ConnectError::Unreachable(match last_error {
        Some(e) => describe_io(&e),
        None => tr!(
            "nenhum endereço para {host}",
            "no address for {host}",
            host = params.host
        ),
    }))
}

/// Aplica o prazo da conexão: estourar vira [`ConnectError::Timeout`].
async fn within<T>(
    limit: Duration,
    work: impl Future<Output = Result<T, ConnectError>>,
) -> Result<T, ConnectError> {
    timeout(limit, work)
        .await
        .unwrap_or(Err(ConnectError::Timeout))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_connection_that_never_completes_times_out() {
        let result = within(
            Duration::from_millis(20),
            std::future::pending::<Result<(), ConnectError>>(),
        )
        .await;
        assert_eq!(result, Err(ConnectError::Timeout));
    }

    #[tokio::test]
    async fn a_connection_that_completes_in_time_keeps_its_result() {
        let result = within(Duration::from_secs(5), async { Ok(7) }).await;
        assert_eq!(result, Ok(7));
        let result: Result<(), _> = within(Duration::from_secs(5), async {
            Err(ConnectError::Unreachable("x".into()))
        })
        .await;
        assert_eq!(result, Err(ConnectError::Unreachable("x".into())));
    }
}
