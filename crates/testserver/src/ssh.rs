//! Servidor SSH de laboratório baseado no `russh`.

use std::borrow::Cow;
use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use russh::keys::ssh_key::{LineEnding, PrivateKey, PublicKey};
use russh::keys::{Algorithm, HashAlg};
use russh::server::{
    Auth, ChannelOpenHandle, Config, Handler, Msg, PublicKeyOffer, Response, Session,
    VerifiedPublicKey, start_stream,
};
use russh::{
    Channel, ChannelId, ChannelOpenFailure, MethodKind, MethodSet, Preferred, Pty, cipher, kex, mac,
};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, oneshot};
use tokio::task::{JoinHandle, JoinSet};

use crate::shell::{Action, Shell, flood_line};

/// Quantas linhas de `flood` vão juntas em uma mensagem SSH.
const FLOOD_BATCH: usize = 256;

/// Configuração do servidor.
#[derive(Clone)]
pub struct Options {
    /// Usuário aceito.
    pub user: String,
    /// Senha aceita (método `password`, ou `keyboard-interactive` com
    /// [`Options::keyboard_interactive_only`]). `None` não aceita senha.
    pub password: Option<String>,
    /// Só oferece `keyboard-interactive` (um prompt de senha sem eco).
    pub keyboard_interactive_only: bool,
    /// Com `keyboard-interactive`: depois da senha pede este código (com eco).
    pub keyboard_interactive_code: Option<String>,
    /// Chaves públicas aceitas, em formato OpenSSH.
    pub authorized_keys: Vec<String>,
    /// Chaves do servidor. Vazio: uma ed25519 gerada na hora.
    pub host_keys: Vec<PrivateKey>,
    /// Só negocia algoritmos antigos (kex group14-sha1, aes128-cbc, hmac-sha1).
    pub legacy_only: bool,
    /// Aceita servir de salto (`direct-tcpip`).
    pub forwarding: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            user: "lab".into(),
            password: Some("lab".into()),
            keyboard_interactive_only: false,
            keyboard_interactive_code: None,
            authorized_keys: Vec::new(),
            host_keys: Vec::new(),
            legacy_only: false,
            forwarding: true,
        }
    }
}

/// Servidor em execução. Descartar encerra o servidor e as conexões.
pub struct Server {
    /// Endereço em loopback e porta sorteada.
    pub addr: SocketAddr,
    /// Chave pública da primeira host key, `algoritmo base64`.
    pub host_key_openssh: String,
    /// Todas as host keys, na ordem das [`Options::host_keys`].
    pub host_keys_openssh: Vec<String>,
    shared: Arc<Shared>,
    task: JoinHandle<()>,
}

impl Server {
    /// Tentativas de senha recebidas (`password` e `keyboard-interactive`).
    pub fn password_attempts(&self) -> usize {
        self.shared.password_attempts.load(Ordering::SeqCst)
    }

    /// Autenticações por chave pública com assinatura válida recebidas.
    pub fn key_attempts(&self) -> usize {
        self.shared.key_attempts.load(Ordering::SeqCst)
    }

    /// Conexões TCP aceitas desde o início.
    pub fn total_connections(&self) -> usize {
        self.shared.total.load(Ordering::SeqCst)
    }

    /// Conexões TCP ainda abertas.
    pub fn open_connections(&self) -> usize {
        self.shared.open.load(Ordering::SeqCst)
    }

    /// Terminal (`TERM`) pedido na última sessão.
    pub fn last_term(&self) -> Option<String> {
        self.shared.last_term.lock().ok().and_then(|t| t.clone())
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[derive(Default)]
struct Shared {
    password_attempts: AtomicUsize,
    key_attempts: AtomicUsize,
    total: AtomicUsize,
    open: AtomicUsize,
    last_term: Mutex<Option<String>>,
}

/// Decrementa `open` quando a conexão termina, de qualquer jeito.
struct OpenGuard(Arc<Shared>);

impl Drop for OpenGuard {
    fn drop(&mut self) {
        self.0.open.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Gera uma host key ed25519 em memória.
pub fn generate_ed25519() -> io::Result<PrivateKey> {
    PrivateKey::random(&mut rand::rng(), Algorithm::Ed25519).map_err(io::Error::other)
}

/// Chave pública no formato `algoritmo base64`, sem comentário.
pub fn public_openssh(key: &PrivateKey) -> io::Result<String> {
    let line = key.public_key().to_openssh().map_err(io::Error::other)?;
    Ok(line
        .split_whitespace()
        .take(2)
        .collect::<Vec<_>>()
        .join(" "))
}

/// Chave privada no formato OpenSSH (texto), para gravar em arquivo.
pub fn private_openssh(key: &PrivateKey) -> io::Result<String> {
    let pem = key.to_openssh(LineEnding::LF).map_err(io::Error::other)?;
    Ok(pem.to_string())
}

/// Sobe o servidor em `127.0.0.1` numa porta livre.
pub async fn spawn_ssh(options: Options) -> io::Result<Server> {
    spawn_ssh_on(options, 0).await
}

/// Como [`spawn_ssh`], mas numa porta escolhida (0 sorteia).
pub async fn spawn_ssh_on(mut options: Options, port: u16) -> io::Result<Server> {
    if options.host_keys.is_empty() {
        options.host_keys.push(generate_ed25519()?);
    }
    let host_keys_openssh = options
        .host_keys
        .iter()
        .map(public_openssh)
        .collect::<io::Result<Vec<_>>>()?;
    let authorized = options
        .authorized_keys
        .iter()
        .map(|line| PublicKey::from_openssh(line).map_err(io::Error::other))
        .collect::<io::Result<Vec<_>>>()?;

    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    let addr = listener.local_addr()?;
    let config = Arc::new(build_config(&options, !authorized.is_empty()));
    let shared = Arc::new(Shared::default());
    let state = Arc::new(State {
        user: options.user,
        password: options.password,
        keyboard_interactive_only: options.keyboard_interactive_only,
        code: options.keyboard_interactive_code,
        authorized,
        forwarding: options.forwarding,
    });

    let task = tokio::spawn(accept_loop(listener, config, state, shared.clone()));
    Ok(Server {
        addr,
        host_key_openssh: host_keys_openssh.first().cloned().unwrap_or_default(),
        host_keys_openssh,
        shared,
        task,
    })
}

fn build_config(options: &Options, has_keys: bool) -> Config {
    let mut methods = MethodSet::empty();
    if options.password.is_some() {
        methods.push(if options.keyboard_interactive_only {
            MethodKind::KeyboardInteractive
        } else {
            MethodKind::Password
        });
    }
    if has_keys {
        methods.push(MethodKind::PublicKey);
    }
    let mut config = Config::default();
    config.methods = methods;
    config.keys = options.host_keys.clone();
    config.auth_rejection_time = Duration::from_millis(20);
    config.auth_rejection_time_initial = Some(Duration::ZERO);
    config.inactivity_timeout = Some(Duration::from_secs(300));
    if options.legacy_only {
        // Só a troca de chaves, a cifra e o MAC são antigos; a host key
        // continua moderna.
        config.preferred = Preferred {
            kex: Cow::Owned(vec![
                kex::DH_G14_SHA1,
                kex::EXTENSION_SUPPORT_AS_SERVER,
                kex::EXTENSION_OPENSSH_STRICT_KEX_AS_SERVER,
            ]),
            cipher: Cow::Owned(vec![cipher::AES_128_CBC]),
            mac: Cow::Owned(vec![mac::HMAC_SHA1]),
            key: Cow::Owned(vec![
                Algorithm::Ed25519,
                Algorithm::Rsa {
                    hash: Some(HashAlg::Sha256),
                },
            ]),
            ..Preferred::DEFAULT
        };
    }
    config
}

struct State {
    user: String,
    password: Option<String>,
    keyboard_interactive_only: bool,
    code: Option<String>,
    authorized: Vec<PublicKey>,
    forwarding: bool,
}

async fn accept_loop(
    listener: TcpListener,
    config: Arc<Config>,
    state: Arc<State>,
    shared: Arc<Shared>,
) {
    // O `JoinSet` aborta as conexões quando esta tarefa é abortada.
    let mut connections = JoinSet::new();
    loop {
        let Ok((stream, _)) = listener.accept().await else {
            return;
        };
        shared.total.fetch_add(1, Ordering::SeqCst);
        shared.open.fetch_add(1, Ordering::SeqCst);
        let guard = OpenGuard(shared.clone());
        let (kill_tx, kill_rx) = oneshot::channel();
        let handler = Connection::new(state.clone(), shared.clone(), kill_tx);
        let config = config.clone();
        connections.spawn(async move {
            let _guard = guard;
            let _ = stream.set_nodelay(true);
            let Ok((_handle, session)) = start_stream(config, stream, handler).await else {
                return;
            };
            // Soltar `session` solta o socket: o cliente vê a conexão cair.
            tokio::select! {
                _ = session => {}
                _ = kill_rx => {}
            }
        });
        while connections.try_join_next().is_some() {}
    }
}

/// Uma conexão SSH.
struct Connection {
    state: Arc<State>,
    shared: Arc<Shared>,
    kill: Option<oneshot::Sender<()>>,
    kb_stage: KbStage,
    size: (u32, u32),
    shell: Option<Shell>,
    pump: Option<mpsc::UnboundedSender<Action>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum KbStage {
    Password,
    Code,
}

impl Connection {
    fn new(state: Arc<State>, shared: Arc<Shared>, kill: oneshot::Sender<()>) -> Self {
        Self {
            state,
            shared,
            kill: Some(kill),
            kb_stage: KbStage::Password,
            size: (80, 24),
            shell: None,
            pump: None,
        }
    }

    fn user_ok(&self, user: &str) -> bool {
        user == self.state.user
    }

    fn key_ok(&self, key: &PublicKey) -> bool {
        self.state
            .authorized
            .iter()
            .any(|known| known.key_data() == key.key_data())
    }

    fn send(&self, actions: Vec<Action>) {
        if let Some(pump) = &self.pump {
            for action in actions {
                let _ = pump.send(action);
            }
        }
    }
}

impl Handler for Connection {
    type Error = russh::Error;

    async fn auth_password(&mut self, user: &str, password: &str) -> Result<Auth, Self::Error> {
        self.shared.password_attempts.fetch_add(1, Ordering::SeqCst);
        let accepted = !self.state.keyboard_interactive_only
            && self.user_ok(user)
            && self.state.password.as_deref() == Some(password);
        Ok(if accepted {
            Auth::Accept
        } else {
            Auth::reject()
        })
    }

    async fn auth_keyboard_interactive<'a>(
        &'a mut self,
        user: &str,
        _submethods: &str,
        response: Option<Response<'a>>,
    ) -> Result<Auth, Self::Error> {
        let prompt = |text: &'static str, echo: bool| Auth::Partial {
            name: Cow::Borrowed("Autenticação"),
            instructions: Cow::Borrowed(""),
            prompts: Cow::Owned(vec![(Cow::Borrowed(text), echo)]),
        };
        let Some(response) = response else {
            self.kb_stage = KbStage::Password;
            return Ok(if self.state.password.is_some() && self.user_ok(user) {
                prompt("Password: ", false)
            } else {
                Auth::reject()
            });
        };
        let answer = response
            .into_iter()
            .next()
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
        match self.kb_stage {
            KbStage::Password => {
                self.shared.password_attempts.fetch_add(1, Ordering::SeqCst);
                if !self.user_ok(user) || self.state.password != answer {
                    return Ok(Auth::reject());
                }
                if self.state.code.is_some() {
                    self.kb_stage = KbStage::Code;
                    return Ok(prompt("Código: ", true));
                }
                Ok(Auth::Accept)
            }
            KbStage::Code => Ok(if self.state.code == answer {
                Auth::Accept
            } else {
                Auth::reject()
            }),
        }
    }

    async fn auth_publickey_offered(
        &mut self,
        user: &str,
        offer: PublicKeyOffer<'_>,
    ) -> Result<Auth, Self::Error> {
        Ok(if self.user_ok(user) && self.key_ok(offer.public_key) {
            Auth::Accept
        } else {
            Auth::reject()
        })
    }

    async fn auth_publickey(
        &mut self,
        user: &str,
        key: VerifiedPublicKey<'_>,
    ) -> Result<Auth, Self::Error> {
        self.shared.key_attempts.fetch_add(1, Ordering::SeqCst);
        Ok(if self.user_ok(user) && self.key_ok(key.public_key) {
            Auth::Accept
        } else {
            Auth::reject()
        })
    }

    async fn channel_open_session(
        &mut self,
        _channel: Channel<Msg>,
        reply: ChannelOpenHandle,
        _session: &mut Session,
    ) -> Result<(), Self::Error> {
        reply.accept().await;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    async fn channel_open_direct_tcpip(
        &mut self,
        channel: Channel<Msg>,
        host: &str,
        port: u32,
        _originator: &str,
        _originator_port: u32,
        reply: ChannelOpenHandle,
        _session: &mut Session,
    ) -> Result<(), Self::Error> {
        if !self.state.forwarding {
            reply
                .reject(ChannelOpenFailure::AdministrativelyProhibited)
                .await;
            return Ok(());
        }
        let target = (host.to_owned(), u16::try_from(port).unwrap_or_default());
        tokio::spawn(async move {
            match TcpStream::connect(target).await {
                Ok(mut tcp) => {
                    reply.accept().await;
                    let mut channel = channel.into_stream();
                    let _ = tokio::io::copy_bidirectional(&mut channel, &mut tcp).await;
                }
                Err(_) => reply.reject(ChannelOpenFailure::ConnectFailed).await,
            }
        });
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    async fn pty_request(
        &mut self,
        channel: ChannelId,
        term: &str,
        col_width: u32,
        row_height: u32,
        _pix_width: u32,
        _pix_height: u32,
        _modes: &[(Pty, u32)],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        self.size = (col_width, row_height);
        if let Ok(mut last) = self.shared.last_term.lock() {
            *last = Some(term.to_owned());
        }
        session.channel_success(channel)?;
        Ok(())
    }

    async fn shell_request(
        &mut self,
        channel: ChannelId,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        session.channel_success(channel)?;
        let (tx, rx) = mpsc::unbounded_channel();
        tokio::spawn(pump(session.handle(), channel, rx, self.kill.take()));
        self.pump = Some(tx);
        self.shell = Some(Shell::new(self.size.0, self.size.1));
        self.send(Shell::greeting());
        Ok(())
    }

    async fn data(
        &mut self,
        _channel: ChannelId,
        data: &[u8],
        _session: &mut Session,
    ) -> Result<(), Self::Error> {
        if let Some(shell) = self.shell.as_mut() {
            let actions = shell.feed(data);
            self.send(actions);
        }
        Ok(())
    }

    async fn window_change_request(
        &mut self,
        channel: ChannelId,
        col_width: u32,
        row_height: u32,
        _pix_width: u32,
        _pix_height: u32,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        self.size = (col_width, row_height);
        if let Some(shell) = self.shell.as_mut() {
            shell.resize(col_width, row_height);
        }
        session.channel_success(channel)?;
        Ok(())
    }
}

/// Envia a saída do shell em ordem, respeitando a janela do cliente: o
/// `flood` fica parado enquanto o cliente não lê.
async fn pump(
    handle: russh::server::Handle,
    channel: ChannelId,
    mut actions: mpsc::UnboundedReceiver<Action>,
    mut kill: Option<oneshot::Sender<()>>,
) {
    while let Some(action) = actions.recv().await {
        match action {
            Action::Output(bytes) => {
                if handle.data(channel, bytes).await.is_err() {
                    return;
                }
            }
            Action::Flood(count) => {
                let mut index = 0;
                while index < count {
                    let end = (index + FLOOD_BATCH).min(count);
                    let chunk: String = (index..end).map(flood_line).collect();
                    if handle.data(channel, chunk.into_bytes()).await.is_err() {
                        return;
                    }
                    index = end;
                }
            }
            Action::Exit => {
                let _ = handle.exit_status_request(channel, 0).await;
                let _ = handle.eof(channel).await;
                let _ = handle.close(channel).await;
                // Soltar o `handle` agora pode derrubar o TCP antes de o cliente
                // receber o fim da sessão: espera a conexão terminar sozinha
                // (o `Connection` solta o remetente quando a sessão acaba).
                while actions.recv().await.is_some() {}
                return;
            }
            Action::Drop => {
                if let Some(kill) = kill.take() {
                    let _ = kill.send(());
                }
                return;
            }
        }
    }
}
