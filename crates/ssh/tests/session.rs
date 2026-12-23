//! Sessão estabelecida: eco, redimensionamento, fim, queda, contrapressão e prazos.
#![allow(clippy::unwrap_used)]

mod common;

use std::time::Duration;

use common::{Proxy, Script, User, eventually, next_closed, params, read_until, type_line};
use ynetconsole_ssh::connect;
use ynetconsole_testserver::{Options, spawn_ssh};
use ynetconsole_transport::{Auth, CloseReason, Command, ConnectError, Event, Link, TerminalSize};

#[tokio::test]
async fn banner_echo_and_terminal_type() {
    let server = spawn_ssh(Options::default()).await.unwrap();
    let user = User::trusting();
    let mut p = params(server.addr);
    p.terminal_type = "vt100".into();

    let mut link = connect(p, user.asker.clone()).await.unwrap();
    let text = read_until(&mut link, "lab> ").await;
    assert!(text.contains("Ynetconsole lab"), "{text:?}");

    type_line(&link, "echo olá").await;
    let text = read_until(&mut link, "olá\r\nlab> ").await;
    assert!(text.contains("echo olá"), "{text:?}");
    assert_eq!(server.last_term().as_deref(), Some("vt100"));
}

#[tokio::test]
async fn initial_size_and_resize_reach_the_server() {
    let server = spawn_ssh(Options::default()).await.unwrap();
    let user = User::trusting();
    let mut p = params(server.addr);
    p.size = TerminalSize {
        cols: 100,
        rows: 30,
    };

    let mut link = connect(p, user.asker.clone()).await.unwrap();
    read_until(&mut link, "lab> ").await;
    type_line(&link, "size").await;
    read_until(&mut link, "100x30\r\nlab> ").await;

    link.commands
        .send(Command::Resize(TerminalSize {
            cols: 132,
            rows: 50,
        }))
        .await
        .unwrap();
    type_line(&link, "size").await;
    read_until(&mut link, "132x50\r\nlab> ").await;
}

#[tokio::test]
async fn remote_exit_is_reported_with_status() {
    let server = spawn_ssh(Options::default()).await.unwrap();
    let user = User::trusting();
    let mut link = connect(params(server.addr), user.asker.clone())
        .await
        .unwrap();
    read_until(&mut link, "lab> ").await;

    type_line(&link, "exit").await;
    assert_eq!(
        next_closed(&mut link).await,
        CloseReason::Remote {
            exit_status: Some(0)
        }
    );
    // Closed é o último evento.
    assert!(link.events.recv().await.is_none());
    eventually("servidor sem conexões", || server.open_connections() == 0).await;
}

#[tokio::test]
async fn dropped_tcp_is_a_loss_with_a_reason() {
    let server = spawn_ssh(Options::default()).await.unwrap();
    let user = User::trusting();
    let mut link = connect(params(server.addr), user.asker.clone())
        .await
        .unwrap();
    read_until(&mut link, "lab> ").await;

    type_line(&link, "drop").await;
    let CloseReason::Lost(reason) = next_closed(&mut link).await else {
        panic!("esperava Lost");
    };
    assert!(!reason.trim().is_empty());
    assert!(reason.chars().next().unwrap().is_uppercase(), "{reason}");
}

#[tokio::test]
async fn dropping_the_commands_closes_the_connection() {
    let server = spawn_ssh(Options::default()).await.unwrap();
    let user = User::trusting();
    let mut link = connect(params(server.addr), user.asker.clone())
        .await
        .unwrap();
    read_until(&mut link, "lab> ").await;
    assert_eq!(server.open_connections(), 1);

    drop(link);
    eventually("conexão fechada pelo cliente", || {
        server.open_connections() == 0
    })
    .await;
}

#[tokio::test]
async fn dropping_the_events_closes_the_connection_too() {
    let server = spawn_ssh(Options::default()).await.unwrap();
    let user = User::trusting();
    let link = connect(params(server.addr), user.asker.clone())
        .await
        .unwrap();
    let Link { commands, events } = link;
    drop(events);
    // Mantém `commands` vivo: só o fim do lado de leitura já deve derrubar.
    eventually("conexão fechada", || server.open_connections() == 0).await;
    drop(commands);
}

#[tokio::test]
async fn a_consumer_that_stops_reading_holds_back_the_server() {
    let server = spawn_ssh(Options::default()).await.unwrap();
    // O proxy mede o que o servidor consegue entregar ao socket do cliente.
    let proxy = Proxy::start(server.addr).await;
    let user = User::trusting();
    let mut link = connect(params(proxy.addr), user.asker.clone())
        .await
        .unwrap();
    read_until(&mut link, "lab> ").await;
    let before = proxy.bytes_to_client();

    // Cerca de 64 MB de saída, sem ninguém ler `events`.
    const LINES: usize = 1_000_000;
    type_line(&link, &format!("flood {LINES}")).await;
    tokio::time::sleep(Duration::from_secs(2)).await;

    let parked = proxy.bytes_to_client() - before;
    assert!(parked > 0, "o servidor deveria ter começado a enviar");
    // Só cabe a fila do Link, a janela SSH (2 MiB) e os buffers do TCP.
    assert!(
        parked < 16 * 1024 * 1024,
        "sem contrapressão: {parked} bytes entregues sem ninguém ler"
    );
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(
        proxy.bytes_to_client() - before <= parked + 256 * 1024,
        "o servidor continuou enviando com o consumidor parado"
    );

    // Voltando a ler, tudo chega, na ordem e sem perda.
    let mut expected_next = 0usize;
    let mut carry = Vec::new();
    while expected_next < LINES {
        let event = tokio::time::timeout(Duration::from_secs(30), link.events.recv())
            .await
            .expect("tempo esgotado lendo o flood");
        let Some(Event::Data(chunk)) = event else {
            panic!("fechou em {expected_next}: {event:?}");
        };
        carry.extend_from_slice(&chunk);
        while let Some(end) = carry.windows(2).position(|w| w == b"\r\n") {
            let line: Vec<u8> = carry.drain(..end + 2).collect();
            // O eco do comando digitado também começa com "flood ".
            if line.len() == ynetconsole_testserver::shell::FLOOD_LINE_LEN {
                let n: usize = std::str::from_utf8(&line[6..14]).unwrap().parse().unwrap();
                assert_eq!(n, expected_next, "linha fora de ordem ou perdida");
                expected_next += 1;
            }
        }
    }
}

#[tokio::test]
async fn sending_keys_works_while_output_is_not_being_read() {
    let server = spawn_ssh(Options::default()).await.unwrap();
    let user = User::trusting();
    let mut link = connect(params(server.addr), user.asker.clone())
        .await
        .unwrap();
    read_until(&mut link, "lab> ").await;
    type_line(&link, "flood 500000").await;
    tokio::time::sleep(Duration::from_millis(500)).await;

    // A fila de comandos continua aceitando teclas com a leitura parada.
    for _ in 0..8 {
        tokio::time::timeout(
            Duration::from_secs(5),
            link.commands.send(Command::Data(b"x".to_vec())),
        )
        .await
        .expect("o envio travou")
        .unwrap();
    }
}

// ---- prazos ----

#[tokio::test]
async fn silent_server_hits_the_connect_timeout() {
    // Aceita o TCP e nunca fala.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let _held = tokio::spawn(async move {
        let mut held = Vec::new();
        while let Ok((stream, _)) = listener.accept().await {
            held.push(stream);
        }
    });
    let user = User::trusting();
    let mut p = params(addr);
    p.connect_timeout = Duration::from_millis(600);

    let started = std::time::Instant::now();
    let error = connect(p, user.asker.clone()).await.unwrap_err();
    assert_eq!(error, ConnectError::Timeout);
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[tokio::test]
async fn time_spent_answering_the_user_does_not_count() {
    let server = spawn_ssh(Options::default()).await.unwrap();
    // Duas perguntas (chave e senha), 700 ms cada, com prazo de 1 s.
    let user = User::new(Script {
        trust_host_key: true,
        inputs: vec![vec!["lab"]],
        think: Duration::from_millis(700),
    });
    let mut p = params(server.addr);
    p.auth = Auth::Password(None);
    p.connect_timeout = Duration::from_secs(1);

    let mut link = connect(p, user.asker.clone()).await.unwrap();
    read_until(&mut link, "lab> ").await;
}

#[tokio::test]
async fn the_deadline_runs_again_after_the_answer() {
    // O usuário confia na chave; depois o servidor deixa de responder.
    let server = spawn_ssh(Options::default()).await.unwrap();
    let proxy = Proxy::start(server.addr).await;
    let user = User::new(Script {
        trust_host_key: true,
        inputs: vec![],
        think: Duration::from_millis(300),
    });
    proxy.blackhole();
    let mut p = params(proxy.addr);
    p.connect_timeout = Duration::from_millis(800);

    let error = connect(p, user.asker.clone()).await.unwrap_err();
    assert_eq!(error, ConnectError::Timeout);
}

#[tokio::test]
async fn connection_refused_is_unreachable() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    let user = User::silent();

    let error = connect(params(addr), user.asker.clone()).await.unwrap_err();
    assert!(matches!(error, ConnectError::Unreachable(_)), "{error:?}");
}

#[tokio::test]
async fn not_an_ssh_server_is_a_protocol_error() {
    use tokio::io::AsyncWriteExt;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let _ = stream.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n").await;
        }
    });
    let user = User::silent();

    let error = connect(params(addr), user.asker.clone()).await.unwrap_err();
    assert!(matches!(error, ConnectError::Protocol(_)), "{error:?}");
}

#[tokio::test]
async fn keepalive_detects_a_silent_network_failure() {
    let server = spawn_ssh(Options::default()).await.unwrap();
    let proxy = Proxy::start(server.addr).await;
    let user = User::trusting();
    let mut p = params(proxy.addr);
    p.keepalive = Some(Duration::from_millis(300));

    let mut link = connect(p, user.asker.clone()).await.unwrap();
    read_until(&mut link, "lab> ").await;

    proxy.blackhole();
    let CloseReason::Lost(reason) = next_closed(&mut link).await else {
        panic!("esperava Lost");
    };
    assert!(reason.contains("parou de responder"), "{reason}");
}

// ---- algoritmos antigos ----

#[tokio::test]
async fn legacy_only_server_needs_the_legacy_option() {
    let server = spawn_ssh(Options {
        legacy_only: true,
        ..Options::default()
    })
    .await
    .unwrap();
    let user = User::trusting();

    let error = connect(params(server.addr), user.asker.clone())
        .await
        .unwrap_err();
    let ConnectError::Protocol(message) = &error else {
        panic!("{error:?}");
    };
    assert!(message.contains("algoritmo"), "{message}");
    assert!(message.contains("legados"), "{message}");
    assert_eq!(server.password_attempts(), 0);

    let mut p = params(server.addr);
    p.legacy_algorithms = true;
    let mut link = connect(p, user.asker.clone()).await.unwrap();
    read_until(&mut link, "lab> ").await;
}
