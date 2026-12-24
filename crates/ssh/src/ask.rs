//! Perguntas ao usuário durante a conexão, com o prazo pausado.

use tokio::sync::oneshot;
use ynetconsole_core::Secret;
use ynetconsole_transport::{Asker, ConnectError, HostKey, Prompt, Question};

use crate::clock::{Clock, Paused};

/// Pergunta se o usuário confia na chave. Qualquer falha em perguntar
/// (canal fechado, resposta descartada) vale como "não".
pub(crate) async fn confirm_host_key(
    asker: &Asker,
    clock: &Clock,
    host: &str,
    port: u16,
    key: HostKey,
) -> bool {
    let _paused = Paused::new(clock);
    let (reply, answer) = oneshot::channel();
    let question = Question::HostKey {
        host: host.to_owned(),
        port,
        key,
        reply,
    };
    if asker.send(question).await.is_err() {
        return false;
    }
    answer.await.unwrap_or(false)
}

/// Pede uma resposta por prompt. `Cancelled` se o usuário desistir ou
/// ninguém puder responder.
pub(crate) async fn input(
    asker: &Asker,
    clock: &Clock,
    title: String,
    instructions: String,
    prompts: Vec<Prompt>,
) -> Result<Vec<Secret>, ConnectError> {
    let _paused = Paused::new(clock);
    let expected = prompts.len();
    let (reply, answer) = oneshot::channel();
    let question = Question::Input {
        title,
        instructions,
        prompts,
        reply,
    };
    asker
        .send(question)
        .await
        .map_err(|_| ConnectError::Cancelled)?;
    match answer.await {
        Ok(Some(answers)) if answers.len() == expected => Ok(answers),
        _ => Err(ConnectError::Cancelled),
    }
}
