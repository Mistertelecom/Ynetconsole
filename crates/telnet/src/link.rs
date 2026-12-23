//! A tarefa que liga o socket ao [`Link`]: lê, escreve, entra sozinha e mantém
//! a conexão viva, tudo num laço só para que nada fique preso esperando outra
//! parte.

use std::io;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio::time::{Instant, sleep_until};
use ynetconsole_core::{pick, tr};
use ynetconsole_transport::{CloseReason, Command, Event, LINK_BUFFER, Link};
use zeroize::Zeroize;

use crate::autologin::AutoLogin;
use crate::protocol::{IAC, NOP, Parser};

const READ_BUFFER: usize = 8 * 1024;
/// Acima disso para de aceitar comandos até o equipamento ler o que já foi.
const OUTBOX_SOFT_LIMIT: usize = 64 * 1024;
/// Respostas de negociação acima disso indicam um equipamento descontrolado.
const OUTBOX_HARD_LIMIT: usize = 1024 * 1024;
const LOGIN_TIMEOUT: Duration = Duration::from_secs(30);
/// Silêncio exigido depois de um pedido de login antes de responder: um
/// pedido de verdade espera pela resposta; uma frase de banner continua.
const LOGIN_SETTLE: Duration = Duration::from_millis(120);

/// Fila de bytes a enviar. Zera a memória quando esvazia (pode ter senha).
#[derive(Default)]
struct Outbox {
    buf: Vec<u8>,
    sent: usize,
}

impl Outbox {
    fn pending(&self) -> &[u8] {
        &self.buf[self.sent..]
    }

    fn len(&self) -> usize {
        self.buf.len() - self.sent
    }

    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn consume(&mut self, n: usize) {
        self.sent += n;
        if self.sent >= self.buf.len() {
            self.clear();
        }
    }

    fn clear(&mut self) {
        self.buf.zeroize();
        self.sent = 0;
    }
}

pub(crate) fn spawn(
    stream: TcpStream,
    parser: Parser,
    login: Option<AutoLogin>,
    keepalive: Option<Duration>,
) -> Link {
    let (commands, command_rx) = mpsc::channel(LINK_BUFFER);
    let (event_tx, events) = mpsc::channel(LINK_BUFFER);
    tokio::spawn(run(stream, parser, login, keepalive, command_rx, event_tx));
    Link { commands, events }
}

/// Espera até `at`; sem prazo, espera para sempre.
async fn wait_until(at: Option<Instant>) {
    match at {
        Some(at) => sleep_until(at).await,
        None => std::future::pending().await,
    }
}

async fn run(
    stream: TcpStream,
    mut parser: Parser,
    mut login: Option<AutoLogin>,
    keepalive: Option<Duration>,
    mut commands: mpsc::Receiver<Command>,
    events: mpsc::Sender<Event>,
) {
    let (mut reader, mut writer) = stream.into_split();
    let mut inbuf = vec![0u8; READ_BUFFER];
    let mut outbox = Outbox::default();
    // Um bloco já lido e ainda não entregue: enquanto existir, não lê mais, e
    // o TCP segura o equipamento. Escrever continua livre.
    let mut undelivered: Option<Vec<u8>> = None;
    let mut closing: Option<CloseReason> = None;
    let login_deadline = login.as_ref().map(|_| Instant::now() + LOGIN_TIMEOUT);
    let mut settle_at: Option<Instant> = None;
    let mut last_write = Instant::now();

    loop {
        if undelivered.is_none()
            && let Some(reason) = closing.take()
        {
            let _ = events.send(Event::Closed(reason)).await;
            return;
        }
        let keepalive_at = keepalive.map(|every| last_write + every);

        tokio::select! {
            () = events.closed() => return,

            written = writer.write(outbox.pending()), if !outbox.is_empty() => {
                match written {
                    Ok(n) if n > 0 => {
                        outbox.consume(n);
                        last_write = Instant::now();
                    }
                    Ok(_) => close_with(&mut closing, &mut outbox, CloseReason::Lost(
                        pick(
                        "Conexão perdida: o equipamento parou de aceitar dados",
                        "Connection lost: the device stopped accepting data",
                    )
                    .into())),
                    Err(e) => close_with(&mut closing, &mut outbox, lost(&e)),
                }
            }

            read = reader.read(&mut inbuf), if undelivered.is_none() && closing.is_none() => {
                match read {
                    Ok(0) => close_with(&mut closing, &mut outbox,
                        CloseReason::Remote { exit_status: None }),
                    Ok(n) => {
                        let mut data = Vec::new();
                        parser.feed(&inbuf[..n], &mut data, &mut outbox.buf);
                        if outbox.len() > OUTBOX_HARD_LIMIT {
                            close_with(&mut closing, &mut outbox, CloseReason::Lost(
                                pick(
                                "Conexão perdida: negociação Telnet descontrolada",
                                "Connection lost: Telnet negotiation out of control",
                            )
                            .into()));
                        }
                        if let Some(l) = login.as_mut() {
                            l.feed(&data);
                            settle_at = l.pending().map(|_| Instant::now() + LOGIN_SETTLE);
                            if !l.is_active() {
                                login = None;
                                settle_at = None;
                            }
                        }
                        if !data.is_empty() {
                            undelivered = Some(data);
                        }
                    }
                    Err(e) => close_with(&mut closing, &mut outbox, lost(&e)),
                }
            }

            command = commands.recv(),
                if closing.is_none() && outbox.len() < OUTBOX_SOFT_LIMIT =>
            {
                match command {
                    Some(Command::Data(bytes)) => {
                        if !bytes.is_empty() {
                            // A pessoa assumiu o teclado.
                            login = None;
                            settle_at = None;
                            parser.encode(&bytes, &mut outbox.buf);
                        }
                    }
                    Some(Command::Resize(size)) => parser.resize(size, &mut outbox.buf),
                    // Quem usa o Link largou os comandos: encerra.
                    None => return,
                }
            }

            permit = events.reserve(), if undelivered.is_some() => {
                match (permit, undelivered.take()) {
                    (Ok(permit), Some(data)) => permit.send(Event::Data(data)),
                    _ => return,
                }
            }

            () = wait_until(settle_at) => {
                settle_at = None;
                if let Some(l) = login.as_mut() {
                    if let Some(mut line) = l.take_line() {
                        line.push(b'\r');
                        parser.encode(&line, &mut outbox.buf);
                    }
                    if !l.is_active() {
                        login = None;
                    }
                }
            }

            () = wait_until(login_deadline), if login.is_some() => {
                tracing::debug!("entrada automática: prazo esgotado");
                login = None;
                settle_at = None;
            }

            () = wait_until(keepalive_at) => {
                last_write = Instant::now();
                if outbox.is_empty() {
                    outbox.buf.extend([IAC, NOP]);
                }
            }
        }
    }
}

fn close_with(closing: &mut Option<CloseReason>, outbox: &mut Outbox, reason: CloseReason) {
    outbox.clear();
    closing.get_or_insert(reason);
}

fn lost(error: &io::Error) -> CloseReason {
    CloseReason::Lost(tr!(
        "Conexão perdida: {reason}",
        "Connection lost: {reason}",
        reason = describe_io(error)
    ))
}

/// Texto (no idioma atual) para os erros de rede mais comuns.
pub(crate) fn describe_io(error: &io::Error) -> String {
    use io::ErrorKind as K;
    match error.kind() {
        K::ConnectionRefused => pick(
            "conexão recusada pelo equipamento",
            "connection refused by the device",
        )
        .into(),
        K::ConnectionReset => pick(
            "conexão reiniciada pelo equipamento",
            "connection reset by the device",
        )
        .into(),
        K::ConnectionAborted => pick("conexão interrompida", "connection aborted").into(),
        K::BrokenPipe => pick("conexão encerrada", "connection closed").into(),
        K::TimedOut => pick("tempo esgotado", "timed out").into(),
        K::NotConnected => pick("sem conexão", "not connected").into(),
        K::HostUnreachable => pick("equipamento inacessível", "device unreachable").into(),
        K::NetworkUnreachable => pick("rede inacessível", "network unreachable").into(),
        K::AddrNotAvailable | K::InvalidInput => {
            pick("endereço inválido", "invalid address").into()
        }
        _ => error.to_string(),
    }
}
