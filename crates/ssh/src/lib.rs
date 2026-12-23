//! Cliente SSH do Ynetconsole.
//!
//! [`connect`] abre a conexão (TCP, chave do servidor, autenticação, PTY e
//! shell) e devolve um [`Link`]. Enquanto o consumidor não lê `events`, o
//! cliente também não lê o socket.

mod algorithms;
mod ask;
mod auth;
mod clock;
mod error;
mod handler;
mod keyfile;
mod link;

use std::sync::{Arc, Mutex};

use russh::ChannelMsg;
use russh::client::{self, Handle, Msg};
use russh::keys::PublicKey;
use tokio::net::TcpStream;
use ynetconsole_transport::{Asker, ConnectError, ConnectParams, Link};

use crate::auth::AuthContext;
use crate::clock::Clock;
use crate::handler::{ClientHandler, LostReason};

/// Conecta por SSH e abre um shell com PTY.
///
/// `connect_timeout` vale para TCP, handshake, autenticação e abertura do
/// shell; o tempo esperando o usuário responder uma [`ynetconsole_transport::Question`]
/// não conta.
pub async fn connect(params: ConnectParams, asker: Asker) -> Result<Link, ConnectError> {
    // Chave registrada ilegível é um defeito do cadastro: não conecta.
    let known = params
        .known_host_key
        .as_deref()
        .map(parse_known_key)
        .transpose()?;
    // Arquivo de chave inválido ou frase errada: falha antes de tocar na rede.
    // Com prazo: um disco ou compartilhamento que não responde não trava a aba.
    let prepared = tokio::time::timeout(params.connect_timeout, auth::prepare(&params))
        .await
        .map_err(|_| ConnectError::KeyFile("o arquivo da chave não respondeu a tempo".into()))??;

    tracing::debug!(host = %params.host, port = params.port, "SSH: conectando");
    let clock = Clock::start(params.connect_timeout);
    let session = establish(&params, &asker, &clock, known, prepared);
    tokio::select! {
        result = session => result,
        () = clock.expired() => Err(ConnectError::Timeout),
    }
}

fn parse_known_key(line: &str) -> Result<PublicKey, ConnectError> {
    PublicKey::from_openssh(line.trim()).map_err(|_| {
        ConnectError::Protocol("a chave registrada para este equipamento é inválida".into())
    })
}

async fn establish(
    params: &ConnectParams,
    asker: &Asker,
    clock: &Arc<Clock>,
    known: Option<PublicKey>,
    prepared: auth::PreparedAuth,
) -> Result<Link, ConnectError> {
    let config = Arc::new(algorithms::client_config(params, known.as_ref()));
    let stream = open_tcp(&params.host, params.port).await?;

    let lost: LostReason = Arc::new(Mutex::new(None));
    let handler = ClientHandler {
        known,
        strict: params.strict_host_key,
        asker: asker.clone(),
        clock: clock.clone(),
        lost: lost.clone(),
    };
    let mut handle = client::connect_stream(config, stream, handler)
        .await
        .map_err(ConnectError::from)?;

    auth::authenticate(
        &mut handle,
        AuthContext {
            params,
            asker,
            clock,
            prepared,
        },
    )
    .await?;

    let channel = open_shell(&handle, params).await?;
    Ok(link::spawn(handle, channel, lost))
}

/// Resolve o nome e tenta cada endereço em ordem.
async fn open_tcp(host: &str, port: u16) -> Result<TcpStream, ConnectError> {
    let addrs: Vec<_> = tokio::net::lookup_host((host, port))
        .await
        .map_err(|_| ConnectError::Unreachable("não foi possível resolver o endereço".into()))?
        .collect();
    let mut last = None;
    for addr in addrs {
        match TcpStream::connect(addr).await {
            Ok(stream) => {
                // Teclas e respostas curtas: sem atraso do algoritmo de Nagle.
                let _ = stream.set_nodelay(true);
                return Ok(stream);
            }
            Err(error) => last = Some(error::io_error(&error)),
        }
    }
    Err(last.unwrap_or_else(|| {
        ConnectError::Unreachable("o nome não corresponde a nenhum endereço".into())
    }))
}

/// Abre o canal, pede PTY e shell e espera as duas respostas do servidor.
async fn open_shell(
    handle: &Handle<ClientHandler>,
    params: &ConnectParams,
) -> Result<russh::Channel<Msg>, ConnectError> {
    let mut channel = handle
        .channel_open_session()
        .await
        .map_err(|_| ConnectError::Protocol("o equipamento não abriu a sessão".into()))?;
    channel
        .request_pty(
            true,
            &params.terminal_type,
            u32::from(params.size.cols),
            u32::from(params.size.rows),
            0,
            0,
            &[],
        )
        .await
        .map_err(|_| ConnectError::Protocol("falha ao pedir o terminal (PTY)".into()))?;
    expect_reply(&mut channel, "o equipamento recusou o terminal (PTY)").await?;
    channel
        .request_shell(true)
        .await
        .map_err(|_| ConnectError::Protocol("falha ao pedir o shell".into()))?;
    expect_reply(&mut channel, "o equipamento recusou abrir o shell").await?;
    Ok(channel)
}

async fn expect_reply(
    channel: &mut russh::Channel<Msg>,
    refused: &str,
) -> Result<(), ConnectError> {
    loop {
        match channel.wait().await {
            Some(ChannelMsg::Success) => return Ok(()),
            Some(ChannelMsg::Failure) => return Err(ConnectError::Protocol(refused.to_owned())),
            Some(ChannelMsg::Close | ChannelMsg::Eof) | None => {
                return Err(ConnectError::Protocol(
                    "o equipamento encerrou a sessão antes de abrir o shell".into(),
                ));
            }
            Some(_) => {}
        }
    }
}
