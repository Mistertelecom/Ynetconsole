//! Túnel por um salto SSH (`direct-tcpip`, o mesmo do `ssh -J`).

use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};

use russh::client::{Handle, Msg};
use russh::{ChannelOpenFailure, ChannelStream};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use ynetconsole_core::{pick, tr};
use ynetconsole_transport::{BoxStream, ConnectError};

use crate::error::negotiation_error;
use crate::handler::ClientHandler;

/// O canal e a sessão que o carrega: a sessão com o salto vive enquanto o
/// túnel existir e acaba junto com ele.
struct Tunnel {
    channel: ChannelStream<Msg>,
    _session: Handle<ClientHandler>,
}

pub(crate) async fn open(
    session: Handle<ClientHandler>,
    host: &str,
    port: u16,
) -> Result<BoxStream, ConnectError> {
    let channel = session
        .channel_open_direct_tcpip(host, u32::from(port), "127.0.0.1", 0)
        .await
        .map_err(|error| refused(&error, host, port))?;
    Ok(Box::new(Tunnel {
        channel: channel.into_stream(),
        _session: session,
    }))
}

fn refused(error: &russh::Error, host: &str, port: u16) -> ConnectError {
    match error {
        russh::Error::ChannelOpenFailure(ChannelOpenFailure::ConnectFailed) => {
            ConnectError::Unreachable(tr!(
                "o salto não alcançou {host}:{port}",
                "the jump could not reach {host}:{port}"
            ))
        }
        russh::Error::ChannelOpenFailure(_) => ConnectError::Protocol(
            pick(
                "ele não permite repassar conexões. Libere o encaminhamento TCP no equipamento (MikroTik: /ip ssh, forwarding-enabled; Linux: AllowTcpForwarding)",
                "it does not allow forwarding connections. Enable TCP forwarding on the device (MikroTik: /ip ssh, forwarding-enabled; Linux: AllowTcpForwarding)",
            )
            .into(),
        ),
        other => negotiation_error(other),
    }
}

impl AsyncRead for Tunnel {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.channel).poll_read(cx, buf)
    }
}

impl AsyncWrite for Tunnel {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.channel).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.channel).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.channel).poll_shutdown(cx)
    }
}
