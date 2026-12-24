//! Apoio dos testes de integração: parâmetros padrão, um "usuário" que responde
//! às perguntas e leitura do `Link` com prazo.
#![allow(dead_code, clippy::unwrap_used)]

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::Instant;
use ynetconsole_core::Secret;
use ynetconsole_transport::{
    Asker, Auth, ConnectParams, Event, HostKey, Link, Prompt, Question, TerminalSize,
};

pub const TIMEOUT: Duration = Duration::from_secs(20);

pub fn params(addr: SocketAddr) -> ConnectParams {
    ConnectParams {
        host: addr.ip().to_string(),
        port: addr.port(),
        username: "lab".into(),
        auth: Auth::Password(Some(Secret::new("lab"))),
        size: TerminalSize { cols: 80, rows: 24 },
        terminal_type: "xterm".into(),
        connect_timeout: Duration::from_secs(15),
        keepalive: None,
        known_host_key: None,
        strict_host_key: false,
        legacy_algorithms: false,
    }
}

/// O que o "usuário" viu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seen {
    HostKey(HostKey),
    Input {
        title: String,
        instructions: String,
        prompts: Vec<Prompt>,
    },
}

/// Respostas do "usuário". Cada pergunta `Input` consome a próxima de
/// `inputs`; sem resposta, cancela.
#[derive(Default)]
pub struct Script {
    pub trust_host_key: bool,
    pub inputs: Vec<Vec<&'static str>>,
    /// Demora antes de responder qualquer pergunta.
    pub think: Duration,
}

pub struct User {
    pub asker: Asker,
    seen: Arc<Mutex<Vec<Seen>>>,
    _task: JoinHandle<()>,
}

impl User {
    pub fn new(script: Script) -> Self {
        let (asker, mut questions) = mpsc::channel::<Question>(8);
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        let task = tokio::spawn(async move {
            let mut inputs = script.inputs.into_iter();
            while let Some(question) = questions.recv().await {
                tokio::time::sleep(script.think).await;
                match question {
                    Question::HostKey { key, reply, .. } => {
                        log.lock().unwrap().push(Seen::HostKey(key));
                        let _ = reply.send(script.trust_host_key);
                    }
                    Question::Input {
                        title,
                        instructions,
                        prompts,
                        reply,
                    } => {
                        log.lock().unwrap().push(Seen::Input {
                            title,
                            instructions,
                            prompts,
                        });
                        let answers = inputs
                            .next()
                            .map(|values| values.into_iter().map(Secret::new).collect());
                        let _ = reply.send(answers);
                    }
                }
            }
        });
        Self {
            asker,
            seen,
            _task: task,
        }
    }

    /// Usuário que confia em chaves novas e não tem mais nada a dizer.
    pub fn trusting() -> Self {
        Self::new(Script {
            trust_host_key: true,
            ..Script::default()
        })
    }

    /// Usuário que nunca deveria ser incomodado.
    pub fn silent() -> Self {
        Self::new(Script::default())
    }

    pub fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }
}

/// Lê eventos até o texto acumulado conter `needle`. Devolve tudo o que leu.
pub async fn read_until(link: &mut Link, needle: &str) -> String {
    let deadline = Instant::now() + TIMEOUT;
    let mut text = String::new();
    while !text.contains(needle) {
        let left = deadline.saturating_duration_since(Instant::now());
        match tokio::time::timeout(left, link.events.recv()).await {
            Ok(Some(Event::Data(bytes))) => text.push_str(&String::from_utf8_lossy(&bytes)),
            Ok(Some(Event::Closed(reason))) => {
                panic!("conexão fechada ({reason:?}) antes de aparecer {needle:?}; leu {text:?}")
            }
            Ok(None) => panic!("eventos acabaram antes de aparecer {needle:?}; leu {text:?}"),
            Err(_) => panic!("tempo esgotado esperando {needle:?}; leu {text:?}"),
        }
    }
    text
}

/// Digita `line` (sem Enter) e depois Enter.
pub async fn type_line(link: &Link, line: &str) {
    link.commands
        .send(ynetconsole_transport::Command::Data(
            format!("{line}\r").into_bytes(),
        ))
        .await
        .expect("enviar comando");
}

/// Espera o próximo `Closed`, ignorando dados.
pub async fn next_closed(link: &mut Link) -> ynetconsole_transport::CloseReason {
    let deadline = Instant::now() + TIMEOUT;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match tokio::time::timeout(left, link.events.recv()).await {
            Ok(Some(Event::Data(_))) => {}
            Ok(Some(Event::Closed(reason))) => return reason,
            Ok(None) => panic!("eventos acabaram sem Closed"),
            Err(_) => panic!("tempo esgotado esperando Closed"),
        }
    }
}

/// Espera uma condição ficar verdadeira.
pub async fn eventually(what: &str, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !condition() {
        assert!(Instant::now() < deadline, "tempo esgotado: {what}");
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

/// Proxy TCP que pode "engolir" o tráfego sem fechar o socket.
pub struct Proxy {
    pub addr: SocketAddr,
    blackhole: Arc<std::sync::atomic::AtomicBool>,
    to_client: Arc<std::sync::atomic::AtomicUsize>,
    _task: JoinHandle<()>,
}

impl Proxy {
    pub async fn start(target: SocketAddr) -> Self {
        use std::sync::atomic::AtomicBool;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind proxy");
        let addr = listener.local_addr().expect("addr");
        let blackhole = Arc::new(AtomicBool::new(false));
        let flag = blackhole.clone();
        let to_client = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = to_client.clone();
        let task = tokio::spawn(async move {
            while let Ok((client, _)) = listener.accept().await {
                let Ok(server) = tokio::net::TcpStream::connect(target).await else {
                    continue;
                };
                let (cr, cw) = client.into_split();
                let (sr, sw) = server.into_split();
                tokio::spawn(forward(cr, sw, flag.clone(), None));
                tokio::spawn(forward(sr, cw, flag.clone(), Some(counter.clone())));
            }
        });
        Self {
            addr,
            blackhole,
            to_client,
            _task: task,
        }
    }

    /// Bytes do servidor que já chegaram ao socket do cliente.
    pub fn bytes_to_client(&self) -> usize {
        self.to_client.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// A partir daqui nada passa, mas as conexões continuam abertas.
    pub fn blackhole(&self) {
        self.blackhole
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

async fn forward(
    mut from: tokio::net::tcp::OwnedReadHalf,
    mut to: tokio::net::tcp::OwnedWriteHalf,
    blackhole: Arc<std::sync::atomic::AtomicBool>,
    counter: Option<Arc<std::sync::atomic::AtomicUsize>>,
) {
    use std::sync::atomic::Ordering;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut buffer = vec![0u8; 16 * 1024];
    loop {
        let Ok(n) = from.read(&mut buffer).await else {
            return;
        };
        if n == 0 {
            return;
        }
        if blackhole.load(Ordering::SeqCst) {
            continue;
        }
        if to.write_all(&buffer[..n]).await.is_err() {
            return;
        }
        if let Some(counter) = &counter {
            counter.fetch_add(n, Ordering::SeqCst);
        }
    }
}
