//! Prazo da conexão que não conta o tempo gasto esperando o usuário.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use tokio::sync::Notify;
use tokio::time::Instant;

/// Orçamento de tempo: corre enquanto estiver ativo e para durante as
/// perguntas ao usuário ([`Clock::pause`] / [`Clock::resume`]).
#[derive(Debug)]
pub(crate) struct Clock {
    state: Mutex<State>,
    changed: Notify,
}

#[derive(Debug)]
struct State {
    left: Duration,
    running_since: Option<Instant>,
}

impl Clock {
    pub(crate) fn start(budget: Duration) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(State {
                left: budget,
                running_since: Some(Instant::now()),
            }),
            changed: Notify::new(),
        })
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Para o relógio (espera pelo usuário). Não faz nada se já parado.
    pub(crate) fn pause(&self) {
        let mut state = self.lock();
        if let Some(since) = state.running_since.take() {
            state.left = state.left.saturating_sub(since.elapsed());
        }
        drop(state);
        self.changed.notify_one();
    }

    /// Volta a contar.
    pub(crate) fn resume(&self) {
        let mut state = self.lock();
        if state.running_since.is_none() {
            state.running_since = Some(Instant::now());
        }
        drop(state);
        self.changed.notify_one();
    }

    /// Termina quando o orçamento acaba com o relógio correndo.
    pub(crate) async fn expired(&self) {
        loop {
            let notified = self.changed.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            let remaining = {
                let state = self.lock();
                state
                    .running_since
                    .map(|since| state.left.saturating_sub(since.elapsed()))
            };
            match remaining {
                Some(left) if left.is_zero() => return,
                Some(left) => {
                    tokio::select! {
                        () = tokio::time::sleep(left) => {}
                        () = &mut notified => {}
                    }
                }
                None => notified.await,
            }
        }
    }
}

/// Pausa o relógio enquanto vive; religa ao ser solto, inclusive em cancelamento.
pub(crate) struct Paused<'a>(&'a Clock);

impl<'a> Paused<'a> {
    pub(crate) fn new(clock: &'a Clock) -> Self {
        clock.pause();
        Self(clock)
    }
}

impl Drop for Paused<'_> {
    fn drop(&mut self) {
        self.0.resume();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn expires_after_the_budget() {
        let clock = Clock::start(Duration::from_secs(5));
        let start = Instant::now();
        clock.expired().await;
        assert!(start.elapsed() >= Duration::from_secs(5));
    }

    #[tokio::test(start_paused = true)]
    async fn pause_does_not_count() {
        let clock = Clock::start(Duration::from_secs(5));
        let waiter = {
            let clock = clock.clone();
            tokio::spawn(async move { clock.expired().await })
        };
        tokio::time::sleep(Duration::from_secs(3)).await;
        let paused = Paused::new(&clock);
        tokio::time::sleep(Duration::from_secs(100)).await;
        assert!(!waiter.is_finished());
        drop(paused);
        let resumed = Instant::now();
        waiter.await.expect("tarefa");
        let waited = resumed.elapsed();
        assert!(waited >= Duration::from_secs(2), "{waited:?}");
        assert!(waited < Duration::from_secs(3), "{waited:?}");
    }
}
