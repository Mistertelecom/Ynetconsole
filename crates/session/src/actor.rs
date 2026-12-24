//! Ciclo de vida de uma sessão: conectar, repassar bytes, reconectar.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{Semaphore, mpsc, oneshot, watch};
use tokio::time::{Instant, sleep, sleep_until};
use ynetconsole_core::{AuthMethod, HostKeyPolicy, Protocol, pick, tr};
use ynetconsole_manager::{ConnectionSpec, Manager};
use ynetconsole_transport::{
    Asker, Auth, CloseReason, Command, ConnectError, ConnectParams, Event, Link, Question,
    TerminalSize,
};

use crate::charset::Charset;
use crate::registry::{Pending, Shared};
use crate::{PromptInfo, SessionEvent, Sink};

/// Tempo que a saída espera para ir em lote ao terminal.
const FLUSH_AFTER: Duration = Duration::from_millis(8);
const BATCH: usize = 32 * 1024;
const MAX_ATTEMPTS: u32 = 6;
/// Conexão que durou isto zera a contagem de tentativas.
const STABLE_AFTER: Duration = Duration::from_secs(30);

pub(crate) struct Actor {
    pub manager: Arc<Manager>,
    pub handshakes: Arc<Semaphore>,
    pub device_id: String,
    pub auto_reconnect: bool,
    pub sink: Arc<dyn Sink>,
    pub shared: Arc<Shared>,
    pub input: mpsc::Receiver<Vec<u8>>,
    pub size: watch::Receiver<TerminalSize>,
}

pub(crate) async fn run(mut actor: Actor, first: ConnectionSpec, mut stop: oneshot::Receiver<()>) {
    let mut spec = Some(first);
    let mut attempt = 0;
    let mut history = None;
    // `stop` resolve quando o registro descarta a sessão, inclusive no meio de
    // uma conexão: o futuro é largado e o socket fecha junto.
    let closed_by_user = tokio::select! {
        _ = &mut stop => true,
        () = lifecycle(&mut actor, &mut spec, &mut attempt, &mut history) => false,
    };
    actor.shared.drop_questions();
    if closed_by_user {
        finish(&actor.manager, history.take(), "closed", None).await;
        actor.sink.event(SessionEvent::Closed {
            message: pick("Sessão encerrada", "Session closed").into(),
            failed: false,
        });
    }
}

async fn finish(manager: &Manager, history: Option<i64>, outcome: &str, error: Option<&str>) {
    let Some(id) = history else { return };
    if let Err(e) = manager.history_finish(id, outcome, error).await {
        tracing::warn!(error = %e, "histórico não foi gravado");
    }
}

async fn lifecycle(
    actor: &mut Actor,
    spec: &mut Option<ConnectionSpec>,
    attempt: &mut u32,
    history: &mut Option<i64>,
) {
    loop {
        // Relido a cada tentativa: a chave aceita e a senha podem ter mudado.
        let spec = match spec.take() {
            Some(spec) => spec,
            None => match actor.manager.connection_spec(&actor.device_id).await {
                Ok(spec) => spec,
                Err(error) => return closed(actor, error.to_string(), true),
            },
        };
        actor.sink.event(SessionEvent::Connecting);
        let charset = Charset::new(&spec.device.charset);
        *history = actor
            .manager
            .history_start(&spec.device)
            .await
            .inspect_err(|e| tracing::warn!(error = %e, "histórico não foi gravado"))
            .ok();

        let link = match connect(actor, spec).await {
            Ok(link) => link,
            Err(error) => {
                let message = error.to_string();
                let outcome = match error.cause() {
                    ConnectError::AuthFailed => "auth_failed",
                    ConnectError::Cancelled => "closed",
                    _ => "failed",
                };
                finish(&actor.manager, history.take(), outcome, Some(&message)).await;
                // Só falha de rede se repete; senha recusada nunca.
                let transient = matches!(
                    error.cause(),
                    ConnectError::Timeout | ConnectError::Unreachable(_)
                );
                if transient && *attempt > 0 && wait_to_retry(actor, attempt, &message).await {
                    continue;
                }
                return closed(actor, message, error != ConnectError::Cancelled);
            }
        };

        if let Some(id) = *history
            && let Err(e) = actor.manager.history_connected(id).await
        {
            tracing::warn!(error = %e, "histórico não foi gravado");
        }
        actor.sink.event(SessionEvent::Connected);
        let since = Instant::now();
        let reason = pump(actor, link, charset).await;
        if since.elapsed() >= STABLE_AFTER {
            *attempt = 0;
        }

        match reason {
            CloseReason::Remote { exit_status } => {
                finish(&actor.manager, history.take(), "closed", None).await;
                let message = match exit_status {
                    Some(0) | None => pick(
                        "Conexão encerrada pelo equipamento",
                        "Connection closed by the device",
                    )
                    .to_owned(),
                    Some(code) => tr!(
                        "Conexão encerrada pelo equipamento (código {code})",
                        "Connection closed by the device (code {code})"
                    ),
                };
                return closed(actor, message, false);
            }
            CloseReason::Lost(message) => {
                finish(&actor.manager, history.take(), "dropped", Some(&message)).await;
                if actor.auto_reconnect && wait_to_retry(actor, attempt, &message).await {
                    continue;
                }
                return closed(actor, message, true);
            }
        }
    }
}

fn closed(actor: &Actor, message: String, failed: bool) {
    actor.sink.event(SessionEvent::Closed { message, failed });
}

/// Espera crescente (1, 2, 4… 30 s). `false` quando as tentativas acabaram.
async fn wait_to_retry(actor: &mut Actor, attempt: &mut u32, reason: &str) -> bool {
    if *attempt >= MAX_ATTEMPTS {
        return false;
    }
    let delay_secs = (1_u64 << *attempt).min(30);
    *attempt += 1;
    actor.sink.event(SessionEvent::Reconnecting {
        attempt: *attempt,
        delay_secs,
        reason: reason.to_owned(),
    });
    let delay = sleep(Duration::from_secs(delay_secs));
    tokio::pin!(delay);
    loop {
        tokio::select! {
            () = &mut delay => return true,
            Some(_) = actor.input.recv() => {}
        }
    }
}

fn params(spec: ConnectionSpec, size: TerminalSize) -> ConnectParams {
    let device = spec.device;
    let auth = match spec.auth_method {
        AuthMethod::Password => Auth::Password(spec.secret),
        AuthMethod::PrivateKey => Auth::PrivateKey {
            path: PathBuf::from(spec.private_key_path.unwrap_or_default()),
            passphrase: spec.secret,
        },
    };
    ConnectParams {
        host: device.host,
        port: device.port,
        username: spec.username,
        auth,
        size,
        terminal_type: device.terminal_type,
        connect_timeout: Duration::from_secs(device.connect_timeout_secs.into()),
        keepalive: (device.keepalive_secs > 0)
            .then(|| Duration::from_secs(device.keepalive_secs.into())),
        known_host_key: spec.known_host_key,
        strict_host_key: device.host_key_policy == HostKeyPolicy::Strict,
        legacy_algorithms: device.legacy_ssh,
    }
}

/// Passa pelos saltos, se houver, e abre a sessão no destino.
async fn open(
    mut spec: ConnectionSpec,
    size: TerminalSize,
    asker: Asker,
) -> Result<Link, ConnectError> {
    let mut via = None;
    let mut jumps = std::mem::take(&mut spec.jumps).into_iter().peekable();
    while let Some(jump) = jumps.next() {
        let next = &jumps.peek().unwrap_or(&spec).device;
        let name = jump.device.name.clone();
        let tunnel = ynetconsole_ssh::tunnel(
            params(jump, size),
            via.take(),
            &next.host,
            next.port,
            asker.clone(),
        );
        via = Some(tunnel.await.map_err(|error| error.at_jump(&name))?);
    }
    match spec.device.protocol {
        Protocol::Ssh => ynetconsole_ssh::connect_over(params(spec, size), via, asker).await,
        Protocol::Telnet => ynetconsole_telnet::connect_over(params(spec, size), via).await,
    }
}

async fn connect(actor: &mut Actor, spec: ConnectionSpec) -> Result<Link, ConnectError> {
    // O semáforo nunca é fechado.
    let _permit = actor.handshakes.clone().acquire_owned().await.ok();
    let size = *actor.size.borrow_and_update();
    let (asker, mut questions) = mpsc::channel::<Question>(4);
    let connecting = open(spec, size, asker);
    tokio::pin!(connecting);
    loop {
        tokio::select! {
            result = &mut connecting => return result,
            Some(question) = questions.recv() => forward(actor, question),
            // O que se digita antes de conectar é descartado, sem enfileirar.
            Some(_) = actor.input.recv() => {}
        }
    }
}

fn forward(actor: &Actor, question: Question) {
    match question {
        Question::HostKey {
            host,
            port,
            key,
            reply,
        } => {
            let (algorithm, fingerprint) = (key.algorithm.clone(), key.fingerprint.clone());
            let question = actor.shared.ask(Pending::HostKey {
                host: host.clone(),
                port,
                key,
                reply,
            });
            actor.sink.event(SessionEvent::HostKey {
                question,
                host,
                port,
                algorithm,
                fingerprint,
            });
        }
        Question::Input {
            title,
            instructions,
            prompts,
            reply,
        } => {
            let question = actor.shared.ask(Pending::Input(reply));
            actor.sink.event(SessionEvent::Input {
                question,
                title,
                instructions,
                prompts: prompts
                    .into_iter()
                    .map(|p| PromptInfo {
                        label: p.label,
                        echo: p.echo,
                    })
                    .collect(),
            });
        }
    }
}

/// Repassa bytes nos dois sentidos até a conexão acabar.
async fn pump(actor: &mut Actor, mut link: Link, mut charset: Charset) -> CloseReason {
    let mut batch: Vec<u8> = Vec::new();
    let mut flush_at: Option<Instant> = None;
    // Um bloco por vez esperando vaga: enviar nunca trava a leitura.
    let mut outgoing: Option<Command> = None;
    // O tamanho pode ter mudado enquanto conectava.
    let mut resize = actor.size.has_changed().unwrap_or(false);
    let mut input_open = true;
    actor.shared.credit.reset();
    // O que foi digitado antes de conectar não vai para o equipamento.
    while actor.input.try_recv().is_ok() {}

    loop {
        if outgoing.is_none() && resize {
            outgoing = Some(Command::Resize(*actor.size.borrow_and_update()));
            resize = false;
        }
        let reading = actor.shared.credit.available() && batch.len() < BATCH;
        let deadline = flush_at.unwrap_or_else(Instant::now);

        // Em ordem: um redimensionamento passa antes do que foi digitado depois
        // dele, e o temporizador não passa fome sob saída contínua.
        tokio::select! {
            biased;
            Ok(()) = actor.size.changed() => resize = true,
            permit = link.commands.reserve(), if outgoing.is_some() => match permit {
                Ok(permit) => {
                    if let Some(command) = outgoing.take() {
                        permit.send(command);
                    }
                }
                // Quem escreve parou; o motivo chega por `events`.
                Err(_) => {
                    outgoing = None;
                    input_open = false;
                }
            },
            data = actor.input.recv(), if outgoing.is_none() && input_open => match data {
                Some(data) => outgoing = Some(Command::Data(charset.encode(data))),
                None => input_open = false,
            },
            () = sleep_until(deadline), if flush_at.is_some() => {
                flush(actor, &mut batch, &mut flush_at);
            }
            event = link.events.recv(), if reading => match event {
                Some(Event::Data(bytes)) => {
                    charset.decode(&bytes, &mut batch);
                    if batch.len() >= BATCH {
                        flush(actor, &mut batch, &mut flush_at);
                    } else {
                        flush_at.get_or_insert_with(|| Instant::now() + FLUSH_AFTER);
                    }
                }
                Some(Event::Closed(reason)) => {
                    flush(actor, &mut batch, &mut flush_at);
                    return reason;
                }
                None => {
                    flush(actor, &mut batch, &mut flush_at);
                    return CloseReason::Lost(pick("A conexão foi interrompida", "The connection was interrupted").into());
                }
            },
            () = actor.shared.credit.freed.notified(), if !reading => {}
        }
    }
}

fn flush(actor: &Actor, batch: &mut Vec<u8>, flush_at: &mut Option<Instant>) {
    *flush_at = None;
    if !batch.is_empty() {
        actor.shared.credit.spend(batch.len());
        actor.sink.data(std::mem::take(batch));
    }
}
