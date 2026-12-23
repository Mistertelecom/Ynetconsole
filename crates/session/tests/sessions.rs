//! Sessões de ponta a ponta contra o servidor de laboratório.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc;
use tokio::time::timeout;
use ynetconsole_core::{AuthMethod, DeviceInput, HostKeyPolicy, Protocol, Secret};
use ynetconsole_db::Database;
use ynetconsole_manager::Manager;
use ynetconsole_session::{Answer, SessionError, SessionEvent, Sessions, Sink};
use ynetconsole_testserver::{Options, Server, spawn_ssh};
use ynetconsole_vault::MemoryVault;

enum Out {
    Data(Vec<u8>),
    Event(SessionEvent),
}

struct Probe(mpsc::UnboundedSender<Out>);

impl Sink for Probe {
    fn data(&self, bytes: Vec<u8>) {
        let _ = self.0.send(Out::Data(bytes));
    }
    fn event(&self, event: SessionEvent) {
        let _ = self.0.send(Out::Event(event));
    }
}

struct Tab {
    id: u32,
    rx: mpsc::UnboundedReceiver<Out>,
    text: String,
}

impl Tab {
    async fn next(&mut self) -> Out {
        timeout(Duration::from_secs(10), self.rx.recv())
            .await
            .expect("nada chegou em 10 s")
            .expect("sessão acabou")
    }

    async fn event(&mut self) -> SessionEvent {
        loop {
            match self.next().await {
                Out::Data(bytes) => self.text.push_str(&String::from_utf8_lossy(&bytes)),
                Out::Event(event) => return event,
            }
        }
    }

    async fn until(&mut self, sessions: &Sessions, wanted: &str) {
        while !self.text.contains(wanted) {
            if let Out::Data(bytes) = self.next().await {
                sessions.ack(self.id, bytes.len());
                self.text.push_str(&String::from_utf8_lossy(&bytes));
            }
        }
    }
}

struct Lab {
    _dir: tempfile::TempDir,
    manager: Arc<Manager>,
    sessions: Sessions,
}

async fn lab() -> Lab {
    let dir = tempfile::tempdir().unwrap();
    let database = Database::open(&dir.path().join("t.db")).await.unwrap();
    let manager = Arc::new(Manager::new(database, Arc::new(MemoryVault::default())));
    let sessions = Sessions::new(Arc::clone(&manager));
    Lab {
        _dir: dir,
        manager,
        sessions,
    }
}

impl Lab {
    async fn device(&self, port: u16, password: &str) -> String {
        let input = DeviceInput {
            group_id: None,
            credential_id: None,
            name: "lab-01".into(),
            host: "127.0.0.1".into(),
            port: port.into(),
            protocol: Protocol::Ssh,
            username: "lab".into(),
            auth_method: AuthMethod::Password,
            private_key_path: None,
            password: Some(Secret::new(password)),
            clear_password: false,
            description: String::new(),
            vendor: String::new(),
            model: String::new(),
            tags: vec![],
            color: None,
            connect_timeout_secs: 5,
            keepalive_secs: 0,
            host_key_policy: HostKeyPolicy::Ask,
            terminal_type: "xterm".into(),
            charset: "utf-8".into(),
            legacy_ssh: false,
        };
        self.manager.create_device(input).await.unwrap().id
    }

    async fn open(&self, device: &str) -> Tab {
        let (tx, rx) = mpsc::unbounded_channel();
        let id = self
            .sessions
            .open(device, 80, 24, Arc::new(Probe(tx)))
            .await
            .unwrap();
        Tab {
            id,
            rx,
            text: String::new(),
        }
    }

    async fn trust(&self, tab: &Tab, question: u32, trust: bool) {
        self.sessions
            .answer(tab.id, question, Answer::HostKey(trust))
            .await
            .unwrap();
    }

    /// Abre aceitando a chave, se for perguntada, até ficar conectado.
    async fn connected(&self, device: &str) -> Tab {
        let mut tab = self.open(device).await;
        loop {
            match tab.event().await {
                SessionEvent::Connected => return tab,
                SessionEvent::Connecting => {}
                SessionEvent::HostKey { question, .. } => self.trust(&tab, question, true).await,
                other => panic!("evento inesperado: {other:?}"),
            }
        }
    }

    async fn gone(&self) {
        timeout(Duration::from_secs(5), async {
            while self.sessions.count() > 0 {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("sessão não saiu do registro");
    }
}

async fn server() -> Server {
    spawn_ssh(Options::default()).await.unwrap()
}

#[tokio::test]
async fn trusts_key_types_resizes_and_closes() {
    let server = server().await;
    let lab = lab().await;
    let device = lab.device(server.addr.port(), "lab").await;
    let mut tab = lab.connected(&device).await;
    assert_eq!(lab.manager.known_hosts().await.unwrap().len(), 1);

    tab.until(&lab.sessions, "lab> ").await;
    lab.sessions
        .send(tab.id, b"echo ola-mundo\r".to_vec())
        .await
        .unwrap();
    tab.until(&lab.sessions, "ola-mundo\r\n").await;
    lab.sessions.resize(tab.id, 132, 50).unwrap();
    lab.sessions.send(tab.id, b"size\r".to_vec()).await.unwrap();
    tab.until(&lab.sessions, "132").await;
    assert!(matches!(
        lab.sessions.resize(tab.id, 0, 50),
        Err(SessionError::Size)
    ));

    lab.sessions.close(tab.id);
    loop {
        if let SessionEvent::Closed { failed, .. } = tab.event().await {
            assert!(!failed);
            break;
        }
    }
    lab.gone().await;
    assert!(matches!(
        lab.sessions.send(tab.id, b"x".to_vec()).await,
        Err(SessionError::Gone)
    ));
    let history = lab.manager.history().await.unwrap();
    assert_eq!(history[0].outcome.as_deref(), Some("closed"));
    assert!(history[0].connected_at.is_some());

    // Na segunda vez a chave já é conhecida: nenhuma pergunta.
    let mut again = lab.open(&device).await;
    assert_eq!(again.event().await, SessionEvent::Connecting);
    assert_eq!(again.event().await, SessionEvent::Connected);
    lab.sessions.close_all();
    lab.gone().await;
}

#[tokio::test]
async fn refused_password_is_not_retried() {
    let server = server().await;
    let lab = lab().await;
    let device = lab.device(server.addr.port(), "errada").await;
    let mut tab = lab.open(&device).await;
    loop {
        match tab.event().await {
            SessionEvent::HostKey { question, .. } => lab.trust(&tab, question, true).await,
            SessionEvent::Closed { failed, .. } => {
                assert!(failed);
                break;
            }
            SessionEvent::Connecting => {}
            other => panic!("evento inesperado: {other:?}"),
        }
    }
    lab.gone().await;
    assert_eq!(server.password_attempts(), 1);
    let history = lab.manager.history().await.unwrap();
    assert_eq!(history[0].outcome.as_deref(), Some("auth_failed"));
}

#[tokio::test]
async fn refusing_the_key_cancels_and_saves_nothing() {
    let server = server().await;
    let lab = lab().await;
    let device = lab.device(server.addr.port(), "lab").await;
    let mut tab = lab.open(&device).await;
    loop {
        match tab.event().await {
            SessionEvent::HostKey { question, .. } => lab.trust(&tab, question, false).await,
            SessionEvent::Closed { failed, .. } => {
                assert!(!failed);
                break;
            }
            _ => {}
        }
    }
    assert!(lab.manager.known_hosts().await.unwrap().is_empty());
}

#[tokio::test]
async fn reconnects_after_a_drop() {
    let server = server().await;
    let lab = lab().await;
    let device = lab.device(server.addr.port(), "lab").await;
    let mut tab = lab.connected(&device).await;
    tab.until(&lab.sessions, "lab> ").await;
    lab.sessions.send(tab.id, b"drop\r".to_vec()).await.unwrap();

    let mut states = Vec::new();
    loop {
        let event = tab.event().await;
        let done = event == SessionEvent::Connected;
        states.push(event);
        if done {
            break;
        }
    }
    assert!(
        matches!(states[0], SessionEvent::Reconnecting { attempt: 1, .. }),
        "{states:?}"
    );
    tab.text.clear();
    tab.until(&lab.sessions, "lab> ").await;
    let history = lab.manager.history().await.unwrap();
    assert_eq!(history[1].outcome.as_deref(), Some("dropped"));
    lab.sessions.close_all();
}

#[tokio::test]
async fn output_stops_until_the_terminal_confirms() {
    let server = server().await;
    let lab = lab().await;
    let device = lab.device(server.addr.port(), "lab").await;
    let mut tab = lab.connected(&device).await;
    tab.until(&lab.sessions, "lab> ").await;
    lab.sessions
        .send(tab.id, b"flood 100000\r".to_vec())
        .await
        .unwrap();

    // Sem confirmar, a entrega para perto da janela de 512 KiB.
    let mut pending = 0;
    while let Ok(Some(Out::Data(bytes))) = timeout(Duration::from_millis(500), tab.rx.recv()).await
    {
        pending += bytes.len();
        tab.text.push_str(&String::from_utf8_lossy(&bytes));
    }
    assert!(
        (512 * 1024..800 * 1024).contains(&pending),
        "entregue sem confirmação: {pending}"
    );
    // Confirmando, chega até o fim.
    lab.sessions.ack(tab.id, pending);
    while !tab.text.ends_with("lab> ") {
        match tab.next().await {
            Out::Data(bytes) => {
                lab.sessions.ack(tab.id, bytes.len());
                tab.text.push_str(&String::from_utf8_lossy(&bytes));
            }
            Out::Event(event) => panic!("evento inesperado: {event:?}"),
        }
    }
    assert!(tab.text.contains("99999"));
    lab.sessions.close_all();
}

#[tokio::test]
async fn fifty_sessions_at_once_leave_nothing_behind() {
    let server = server().await;
    let lab = lab().await;
    let device = lab.device(server.addr.port(), "lab").await;
    let mut tabs = vec![lab.connected(&device).await];
    for _ in 1..50 {
        tabs.push(lab.open(&device).await);
    }
    for tab in tabs.iter_mut().skip(1) {
        loop {
            match tab.event().await {
                SessionEvent::Connected => break,
                SessionEvent::Connecting => {}
                other => panic!("evento inesperado: {other:?}"),
            }
        }
    }
    assert_eq!(lab.sessions.count(), 50);
    for tab in &mut tabs {
        tab.until(&lab.sessions, "lab> ").await;
    }
    lab.sessions.close_all();
    lab.gone().await;
    timeout(Duration::from_secs(10), async {
        while server.open_connections() > 0 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("conexões ficaram abertas no servidor");
}
