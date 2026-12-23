//! Testes de ponta a ponta: o cliente real contra um "equipamento" que é só um
//! socket controlado pelo teste.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::time::timeout;
use ynetconsole_core::Secret;
use ynetconsole_telnet::connect;
use ynetconsole_transport::{
    Auth, CloseReason, Command, ConnectError, ConnectParams, Event, Link, TerminalSize,
};

const IAC: u8 = 255;
const DONT: u8 = 254;
const DO: u8 = 253;
const WONT: u8 = 252;
const WILL: u8 = 251;
const SB: u8 = 250;
const SE: u8 = 240;
const NOP: u8 = 241;
const ECHO: u8 = 1;
const SGA: u8 = 3;
const TTYPE: u8 = 24;
const NAWS: u8 = 31;

const WAIT: Duration = Duration::from_secs(5);

fn params(port: u16, user: &str, auth: Auth) -> ConnectParams {
    ConnectParams {
        host: "127.0.0.1".into(),
        port,
        username: user.into(),
        auth,
        size: TerminalSize { cols: 80, rows: 24 },
        terminal_type: "xterm".into(),
        connect_timeout: Duration::from_secs(5),
        keepalive: None,
        known_host_key: None,
        strict_host_key: false,
        legacy_algorithms: false,
    }
}

fn with_password(password: &str) -> Auth {
    Auth::Password(Some(Secret::new(password)))
}

async fn open(params: ConnectParams) -> (Link, TcpStream) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let params = ConnectParams { port, ..params };
    let (asker, _) = mpsc::channel(1);
    let (link, accepted) = tokio::join!(connect(params, asker), listener.accept());
    (link.expect("conexão"), accepted.unwrap().0)
}

async fn plain() -> (Link, TcpStream) {
    open(params(0, "", Auth::Password(None))).await
}

async fn with_login(user: &str, password: &str) -> (Link, TcpStream) {
    open(params(0, user, with_password(password))).await
}

async fn read_exact(server: &mut TcpStream, n: usize) -> Vec<u8> {
    let mut buf = vec![0u8; n];
    timeout(WAIT, server.read_exact(&mut buf))
        .await
        .expect("o cliente deveria ter enviado mais bytes")
        .unwrap();
    buf
}

/// O cliente não pode enviar nada durante `quiet`.
async fn expect_silence(server: &mut TcpStream, quiet: Duration) {
    let mut buf = [0u8; 64];
    match timeout(quiet, server.read(&mut buf)).await {
        Err(_) => {}
        Ok(Ok(0)) => panic!("o cliente fechou a conexão"),
        Ok(Ok(n)) => panic!("o cliente enviou algo inesperado: {:?}", &buf[..n]),
        Ok(Err(e)) => panic!("erro de leitura: {e}"),
    }
}

/// Junta eventos `Data` até ter pelo menos `n` bytes.
async fn collect(link: &mut Link, n: usize) -> Vec<u8> {
    let mut all = Vec::new();
    while all.len() < n {
        match timeout(WAIT, link.events.recv()).await.expect("sem evento") {
            Some(Event::Data(d)) => all.extend(d),
            other => panic!("evento inesperado: {other:?}"),
        }
    }
    all
}

async fn next_event(link: &mut Link) -> Option<Event> {
    timeout(WAIT, link.events.recv()).await.expect("sem evento")
}

#[tokio::test]
async fn negotiates_options_and_answers_terminal_type() {
    let (mut link, mut server) = plain().await;
    server
        .write_all(&[
            IAC, DO, TTYPE, IAC, DO, NAWS, IAC, WILL, ECHO, IAC, WILL, SGA, IAC, DO, SGA, IAC, DO,
            99, IAC, WILL, 98,
        ])
        .await
        .unwrap();
    server.write_all(b"ready").await.unwrap();

    let reply = read_exact(&mut server, 3 + 3 + 9 + 3 + 3 + 3 + 3 + 3).await;
    assert_eq!(
        reply,
        [
            IAC, WILL, TTYPE, //
            IAC, WILL, NAWS, //
            IAC, SB, NAWS, 0, 80, 0, 24, IAC, SE, //
            IAC, DO, ECHO, //
            IAC, DO, SGA, //
            IAC, WILL, SGA, //
            IAC, WONT, 99, //
            IAC, DONT, 98,
        ]
    );
    assert_eq!(collect(&mut link, 5).await, b"ready");

    server
        .write_all(&[IAC, SB, TTYPE, 1, IAC, SE])
        .await
        .unwrap();
    let reply = read_exact(&mut server, 4 + 5 + 2).await;
    assert_eq!(
        reply,
        [IAC, SB, TTYPE, 0, b'x', b't', b'e', b'r', b'm', IAC, SE]
    );
    // Nada de negociação vaza para o terminal.
    server.write_all(b"!").await.unwrap();
    assert_eq!(collect(&mut link, 1).await, b"!");
}

#[tokio::test]
async fn auto_login_sends_user_and_password_once() {
    let (mut link, mut server) = with_login("lab", "pw").await;
    server.write_all(b"Welcome\r\nlogin: ").await.unwrap();
    assert_eq!(read_exact(&mut server, 5).await, b"lab\r\0");
    server.write_all(b"\r\nPassword: ").await.unwrap();
    assert_eq!(read_exact(&mut server, 4).await, b"pw\r\0");

    // Senha errada: o equipamento pede de novo e o cliente não insiste.
    server
        .write_all(b"\r\nLogin incorrect\r\nlogin: ")
        .await
        .unwrap();
    expect_silence(&mut server, Duration::from_millis(500)).await;
    server.write_all(b"Password: ").await.unwrap();
    expect_silence(&mut server, Duration::from_millis(500)).await;

    // A senha nunca chega ao terminal.
    let text = collect(&mut link, 1).await;
    drop(link);
    let text = String::from_utf8_lossy(&text);
    assert!(text.contains("Welcome"));
    assert!(!text.contains("pw\r"));
}

#[tokio::test]
async fn auto_login_ignores_password_text_inside_a_banner() {
    let (_link, mut server) = with_login("lab", "pw").await;
    server
        .write_all(b"Do not share your password: with anyone.\r\nlogin: ")
        .await
        .unwrap();
    // O que sai primeiro é o usuário, não a senha.
    assert_eq!(read_exact(&mut server, 5).await, b"lab\r\0");
    expect_silence(&mut server, Duration::from_millis(400)).await;
}

#[tokio::test]
async fn auto_login_waits_when_the_prompt_turns_out_to_be_banner_text() {
    let (_link, mut server) = with_login("lab", "pw").await;
    // O pedido parece estar no fim, mas o texto continua logo em seguida.
    server
        .write_all(b"Banner: type your password:")
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(30)).await;
    server
        .write_all(b" never, to anyone.\r\nUse the console.\r\n")
        .await
        .unwrap();
    expect_silence(&mut server, Duration::from_millis(500)).await;
}

#[tokio::test]
async fn auto_login_for_password_only_devices() {
    let (_link, mut server) = with_login("", "pw").await;
    server.write_all(b"\r\nPassword: ").await.unwrap();
    assert_eq!(read_exact(&mut server, 4).await, b"pw\r\0");
}

#[tokio::test]
async fn auto_login_gives_up_when_the_user_types() {
    let (link, mut server) = with_login("lab", "pw").await;
    link.commands
        .send(Command::Data(b"x".to_vec()))
        .await
        .unwrap();
    assert_eq!(read_exact(&mut server, 1).await, b"x");
    server.write_all(b"login: ").await.unwrap();
    expect_silence(&mut server, Duration::from_millis(500)).await;
}

#[tokio::test]
async fn no_auto_login_without_a_saved_password() {
    let (_link, mut server) = plain().await;
    server.write_all(b"login: ").await.unwrap();
    expect_silence(&mut server, Duration::from_millis(500)).await;
}

#[tokio::test]
async fn byte_255_goes_both_ways() {
    let (mut link, mut server) = plain().await;
    server.write_all(&[b'a', IAC, IAC, b'b']).await.unwrap();
    assert_eq!(collect(&mut link, 3).await, [b'a', 255, b'b']);

    link.commands
        .send(Command::Data(vec![1, 255, 2]))
        .await
        .unwrap();
    assert_eq!(read_exact(&mut server, 4).await, [1, 255, 255, 2]);
}

#[tokio::test]
async fn enter_goes_out_as_cr_nul_and_crlf_stays_single() {
    let (link, mut server) = plain().await;
    link.commands
        .send(Command::Data(b"ls\r".to_vec()))
        .await
        .unwrap();
    assert_eq!(read_exact(&mut server, 4).await, b"ls\r\0");
    link.commands
        .send(Command::Data(b"a\r\nb".to_vec()))
        .await
        .unwrap();
    assert_eq!(read_exact(&mut server, 4).await, b"a\r\nb");
}

#[tokio::test]
async fn incoming_cr_nul_is_a_plain_cr() {
    let (mut link, mut server) = plain().await;
    server.write_all(b"a\r\0b\r\nc").await.unwrap();
    assert_eq!(collect(&mut link, 6).await, b"a\rb\r\nc");
}

#[tokio::test]
async fn resize_is_sent_as_naws_with_255_escaped() {
    let (link, mut server) = plain().await;
    server.write_all(&[IAC, DO, NAWS]).await.unwrap();
    assert_eq!(
        read_exact(&mut server, 3 + 9).await,
        [IAC, WILL, NAWS, IAC, SB, NAWS, 0, 80, 0, 24, IAC, SE]
    );
    link.commands
        .send(Command::Resize(TerminalSize {
            cols: 255,
            rows: 40,
        }))
        .await
        .unwrap();
    assert_eq!(
        read_exact(&mut server, 10).await,
        [IAC, SB, NAWS, 0, IAC, IAC, 0, 40, IAC, SE]
    );
}

#[tokio::test]
async fn resize_is_silent_when_the_server_never_asked_for_naws() {
    let (link, mut server) = plain().await;
    link.commands
        .send(Command::Resize(TerminalSize {
            cols: 100,
            rows: 30,
        }))
        .await
        .unwrap();
    expect_silence(&mut server, Duration::from_millis(300)).await;
}

#[tokio::test]
async fn keepalive_sends_nop_when_idle() {
    let mut p = params(0, "", Auth::Password(None));
    p.keepalive = Some(Duration::from_millis(100));
    let (_link, mut server) = open(p).await;
    assert_eq!(read_exact(&mut server, 2).await, [IAC, NOP]);
    assert_eq!(read_exact(&mut server, 2).await, [IAC, NOP]);
}

#[tokio::test]
async fn keepalive_off_sends_nothing() {
    let (_link, mut server) = plain().await;
    expect_silence(&mut server, Duration::from_millis(400)).await;
}

#[tokio::test]
async fn clean_eof_is_a_remote_close_after_the_pending_data() {
    let (mut link, mut server) = plain().await;
    server.write_all(b"bye").await.unwrap();
    server.shutdown().await.unwrap();
    drop(server);
    assert_eq!(collect(&mut link, 3).await, b"bye");
    assert_eq!(
        next_event(&mut link).await,
        Some(Event::Closed(CloseReason::Remote { exit_status: None }))
    );
    assert_eq!(next_event(&mut link).await, None);
}

#[tokio::test]
async fn connection_reset_is_a_lost_close_with_a_message() {
    let (mut link, server) = plain().await;
    // SO_LINGER 0: o fechamento sai como RST, que é a queda de verdade.
    #[allow(deprecated)]
    server.set_linger(Some(Duration::ZERO)).unwrap();
    drop(server);
    match next_event(&mut link).await {
        Some(Event::Closed(CloseReason::Lost(message))) => {
            assert!(message.starts_with("Conexão perdida"), "{message}");
        }
        other => panic!("esperava Closed(Lost), veio {other:?}"),
    }
    assert_eq!(next_event(&mut link).await, None);
}

#[tokio::test]
async fn a_stalled_consumer_pushes_back_on_the_server_without_blocking_input() {
    const TOTAL: usize = 32 * 1024 * 1024;
    let (mut link, server) = plain().await;
    let (mut server_rx, mut server_tx) = server.into_split();

    let flood = tokio::spawn(async move {
        let chunk = vec![b'x'; 64 * 1024];
        let mut sent = 0;
        while sent < TOTAL {
            server_tx.write_all(&chunk).await.unwrap();
            sent += chunk.len();
        }
        server_tx
    });

    // Ninguém lê `events`: o servidor trava no TCP, não a memória do cliente.
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert!(
        !flood.is_finished(),
        "o cliente leu tudo sem ninguém consumir"
    );

    // Mesmo assim a digitação chega ao equipamento.
    link.commands
        .send(Command::Data(b"ping".to_vec()))
        .await
        .unwrap();
    let mut got = vec![0u8; 4];
    timeout(WAIT, server_rx.read_exact(&mut got))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(got, b"ping");

    // Consumindo, tudo chega.
    let mut received = 0;
    while received < TOTAL {
        match next_event(&mut link).await {
            Some(Event::Data(d)) => received += d.len(),
            other => panic!("evento inesperado: {other:?}"),
        }
    }
    assert_eq!(received, TOTAL);
    drop(flood.await.unwrap());
}

#[tokio::test]
async fn dropping_events_closes_the_socket() {
    let (link, mut server) = plain().await;
    let Link { commands, events } = link;
    drop(events);
    let mut buf = [0u8; 8];
    let n = timeout(WAIT, server.read(&mut buf))
        .await
        .expect("não fechou");
    assert!(matches!(n, Ok(0) | Err(_)));
    drop(commands);
}

#[tokio::test]
async fn dropping_commands_closes_the_socket() {
    let (link, mut server) = plain().await;
    let Link { commands, events } = link;
    drop(commands);
    let mut buf = [0u8; 8];
    let n = timeout(WAIT, server.read(&mut buf))
        .await
        .expect("não fechou");
    assert!(matches!(n, Ok(0) | Err(_)));
    drop(events);
}

#[tokio::test]
async fn private_key_is_not_supported() {
    let auth = Auth::PrivateKey {
        path: "x".into(),
        passphrase: None,
    };
    let (asker, _) = mpsc::channel(1);
    let error = connect(params(23, "u", auth), asker).await.unwrap_err();
    assert!(matches!(error, ConnectError::Protocol(_)), "{error:?}");
}

#[tokio::test]
async fn refused_connection_is_unreachable() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let (asker, _) = mpsc::channel(1);
    let error = connect(params(port, "", Auth::Password(None)), asker)
        .await
        .unwrap_err();
    assert!(matches!(error, ConnectError::Unreachable(_)), "{error:?}");
}
