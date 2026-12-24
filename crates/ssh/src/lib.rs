//! Cliente SSH do Ynetconsole.
//!
//! [`connect`] abre a conexão (TCP, chave do servidor, autenticação, PTY e
//! shell) e devolve um [`Link`]; [`tunnel`] usa um servidor SSH como salto.
//! Enquanto o consumidor não lê `events`, o
//! cliente também não lê o socket.

mod algorithms;
mod ask;
mod auth;
mod clock;
mod error;
mod handler;
mod keyfile;
mod link;
mod tunnel;

use std::sync::{Arc, Mutex};

use russh::ChannelMsg;
use russh::client::{self, Handle, Msg};
use russh::keys::PublicKey;
use tokio::net::TcpStream;
use ynetconsole_core::pick;
use ynetconsole_transport::{Asker, BoxStream, ConnectError, ConnectParams, Link};

use crate::auth::AuthContext;
use crate::clock::Clock;
use crate::handler::{ClientHandler, LostReason};

/// Conecta por SSH e abre um shell com PTY.
///
/// `connect_timeout` vale para TCP, handshake, autenticação e abertura do
/// shell; o tempo esperando o usuário responder uma [`ynetconsole_transport::Question`]
/// não conta.
pub async fn connect(params: ConnectParams, asker: Asker) -> Result<Link, ConnectError> {
    connect_over(params, None, asker).await
}

/// Como [`connect`], falando por `via` (um túnel) em vez de abrir o TCP.
pub async fn connect_over(
    params: ConnectParams,
    via: Option<BoxStream>,
    asker: Asker,
) -> Result<Link, ConnectError> {
    let ready = Ready::check(&params).await?;
    let clock = Clock::start(params.connect_timeout);
    let session = async {
        let (handle, lost) = login(&params, &asker, &clock, via, ready).await?;
        let channel = open_shell(&handle, &params).await?;
        Ok(link::spawn(handle, channel, lost))
    };
    tokio::select! {
        result = session => result,
        () = clock.expired() => Err(ConnectError::Timeout),
    }
}

/// Salto SSH: entra em `params` e pede a ele uma conexão com `host:port`.
///
/// O salto só repassa bytes: a chave e a senha do destino são tratadas daqui,
/// pela conexão feita por dentro do túnel. Descartar o túnel encerra o salto.
pub async fn tunnel(
    params: ConnectParams,
    via: Option<BoxStream>,
    host: &str,
    port: u16,
    asker: Asker,
) -> Result<BoxStream, ConnectError> {
    let ready = Ready::check(&params).await?;
    let clock = Clock::start(params.connect_timeout);
    let session = async {
        let (handle, _) = login(&params, &asker, &clock, via, ready).await?;
        tunnel::open(handle, host, port).await
    };
    tokio::select! {
        result = session => result,
        () = clock.expired() => Err(ConnectError::Timeout),
    }
}

/// O que se confere antes de tocar na rede.
struct Ready {
    known: Option<PublicKey>,
    prepared: auth::PreparedAuth,
}

impl Ready {
    async fn check(params: &ConnectParams) -> Result<Self, ConnectError> {
        // Chave registrada ilegível é um defeito do cadastro: não conecta.
        let known = params
            .known_host_key
            .as_deref()
            .map(parse_known_key)
            .transpose()?;
        // Arquivo de chave inválido ou frase errada: falha antes de tocar na rede.
        // Com prazo: um disco ou compartilhamento que não responde não trava a aba.
        let prepared = tokio::time::timeout(params.connect_timeout, auth::prepare(params))
            .await
            .map_err(|_| {
                ConnectError::KeyFile(
                    pick(
                        "o arquivo da chave não respondeu a tempo",
                        "the key file did not respond in time",
                    )
                    .into(),
                )
            })??;
        Ok(Self { known, prepared })
    }
}

fn parse_known_key(line: &str) -> Result<PublicKey, ConnectError> {
    PublicKey::from_openssh(line.trim()).map_err(|_| {
        ConnectError::Protocol(
            pick(
                "a chave registrada para este equipamento é inválida",
                "the key registered for this device is invalid",
            )
            .into(),
        )
    })
}

/// Handshake, conferência da chave do servidor e autenticação.
async fn login(
    params: &ConnectParams,
    asker: &Asker,
    clock: &Arc<Clock>,
    via: Option<BoxStream>,
    ready: Ready,
) -> Result<(Handle<ClientHandler>, LostReason), ConnectError> {
    tracing::debug!(host = %params.host, port = params.port, tunnel = via.is_some(), "SSH: conectando");
    let Ready { known, prepared } = ready;
    let config = Arc::new(algorithms::client_config(params, known.as_ref()));
    let stream: BoxStream = match via {
        Some(stream) => stream,
        None => Box::new(open_tcp(&params.host, params.port).await?),
    };

    let lost: LostReason = Arc::new(Mutex::new(None));
    let handler = ClientHandler {
        host: params.host.clone(),
        port: params.port,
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
    Ok((handle, lost))
}

/// Resolve o nome e tenta cada endereço em ordem.
async fn open_tcp(host: &str, port: u16) -> Result<TcpStream, ConnectError> {
    let addrs: Vec<_> = tokio::net::lookup_host((host, port))
        .await
        .map_err(|_| {
            ConnectError::Unreachable(
                pick(
                    "não foi possível resolver o endereço",
                    "could not resolve the address",
                )
                .into(),
            )
        })?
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
        ConnectError::Unreachable(
            pick(
                "o nome não corresponde a nenhum endereço",
                "the name does not match any address",
            )
            .into(),
        )
    }))
}

/// Abre o canal, pede PTY e shell e espera as duas respostas do servidor.
async fn open_shell(
    handle: &Handle<ClientHandler>,
    params: &ConnectParams,
) -> Result<russh::Channel<Msg>, ConnectError> {
    let mut channel = handle.channel_open_session().await.map_err(|_| {
        ConnectError::Protocol(
            pick(
                "o equipamento não abriu a sessão",
                "the device did not open the session",
            )
            .into(),
        )
    })?;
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
        .map_err(|_| {
            ConnectError::Protocol(
                pick(
                    "falha ao pedir o terminal (PTY)",
                    "failed to request the terminal (PTY)",
                )
                .into(),
            )
        })?;
    expect_reply(
        &mut channel,
        pick(
            "o equipamento recusou o terminal (PTY)",
            "the device refused the terminal (PTY)",
        ),
    )
    .await?;
    channel.request_shell(true).await.map_err(|_| {
        ConnectError::Protocol(pick("falha ao pedir o shell", "failed to request the shell").into())
    })?;
    expect_reply(
        &mut channel,
        pick(
            "o equipamento recusou abrir o shell",
            "the device refused to open the shell",
        ),
    )
    .await?;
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
                    pick(
                        "o equipamento encerrou a sessão antes de abrir o shell",
                        "the device closed the session before opening the shell",
                    )
                    .into(),
                ));
            }
            Some(_) => {}
        }
    }
}
