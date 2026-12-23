//! Verificação da chave do servidor.
#![allow(clippy::unwrap_used)]

mod common;

use common::{Script, Seen, User, params, read_until};
use russh::keys::ssh_key::{Algorithm, EcdsaCurve, HashAlg, PrivateKey, PublicKey};
use ynetconsole_ssh::connect;
use ynetconsole_testserver::{Options, generate_ed25519, spawn_ssh};
use ynetconsole_transport::ConnectError;

fn fingerprint(openssh: &str) -> String {
    PublicKey::from_openssh(openssh)
        .unwrap()
        .fingerprint(HashAlg::Sha256)
        .to_string()
}

#[tokio::test]
async fn unknown_key_is_asked_and_accepted() {
    let server = spawn_ssh(Options::default()).await.unwrap();
    let user = User::trusting();

    let mut link = connect(params(server.addr), user.asker.clone())
        .await
        .unwrap();
    read_until(&mut link, "lab> ").await;

    let seen = user.seen();
    assert_eq!(seen.len(), 1, "{seen:?}");
    let Seen::HostKey(key) = &seen[0] else {
        panic!("esperava pergunta de chave: {seen:?}");
    };
    assert_eq!(key.algorithm, "ssh-ed25519");
    assert_eq!(key.openssh, server.host_key_openssh);
    assert_eq!(key.fingerprint, fingerprint(&server.host_key_openssh));
    assert!(key.fingerprint.starts_with("SHA256:"));
}

#[tokio::test]
async fn unknown_key_refused_is_cancelled() {
    let server = spawn_ssh(Options::default()).await.unwrap();
    let user = User::new(Script::default());

    let error = connect(params(server.addr), user.asker.clone())
        .await
        .unwrap_err();
    assert_eq!(error, ConnectError::Cancelled);
    assert_eq!(user.seen().len(), 1);
    // Recusar a chave não pode chegar a tentar a senha.
    assert_eq!(server.password_attempts(), 0);
}

#[tokio::test]
async fn strict_mode_rejects_unknown_key_without_asking() {
    let server = spawn_ssh(Options::default()).await.unwrap();
    let user = User::trusting();
    let mut p = params(server.addr);
    p.strict_host_key = true;

    let error = connect(p, user.asker.clone()).await.unwrap_err();
    assert_eq!(error, ConnectError::HostKeyUnknown);
    assert!(user.seen().is_empty());
    assert_eq!(server.password_attempts(), 0);
}

#[tokio::test]
async fn known_key_connects_without_asking() {
    let server = spawn_ssh(Options::default()).await.unwrap();
    let user = User::silent();
    let mut p = params(server.addr);
    p.known_host_key = Some(server.host_key_openssh.clone());
    p.strict_host_key = true;

    let mut link = connect(p, user.asker.clone()).await.unwrap();
    read_until(&mut link, "lab> ").await;
    assert!(user.seen().is_empty());
}

#[tokio::test]
async fn different_key_is_reported_with_both_fingerprints_and_never_asked() {
    let server = spawn_ssh(Options::default()).await.unwrap();
    let other = spawn_ssh(Options::default()).await.unwrap();
    let user = User::trusting();
    let mut p = params(server.addr);
    p.known_host_key = Some(other.host_key_openssh.clone());

    let error = connect(p, user.asker.clone()).await.unwrap_err();
    assert_eq!(
        error,
        ConnectError::HostKeyChanged {
            expected: fingerprint(&other.host_key_openssh),
            presented: fingerprint(&server.host_key_openssh),
        }
    );
    assert!(user.seen().is_empty());
    assert_eq!(server.password_attempts(), 0);
}

#[tokio::test]
async fn known_key_algorithm_is_preferred_so_other_algorithms_do_not_look_like_a_change() {
    // O servidor tem ed25519 e ECDSA; o cliente prefere ed25519, mas a chave
    // confiada é a ECDSA.
    let ed = generate_ed25519().unwrap();
    let ecdsa = PrivateKey::random(
        &mut rand::rng(),
        Algorithm::Ecdsa {
            curve: EcdsaCurve::NistP256,
        },
    )
    .unwrap();
    let server = spawn_ssh(Options {
        host_keys: vec![ed, ecdsa],
        ..Options::default()
    })
    .await
    .unwrap();
    let ecdsa_line = server.host_keys_openssh[1].clone();
    assert!(ecdsa_line.starts_with("ecdsa-sha2-nistp256 "));

    // Controle: sem chave conhecida o servidor apresenta a ed25519.
    let probe = User::trusting();
    connect(params(server.addr), probe.asker.clone())
        .await
        .unwrap();
    assert!(matches!(&probe.seen()[0], Seen::HostKey(k) if k.algorithm == "ssh-ed25519"));

    let user = User::silent();
    let mut p = params(server.addr);
    p.known_host_key = Some(ecdsa_line);
    let mut link = connect(p, user.asker.clone()).await.unwrap();
    read_until(&mut link, "lab> ").await;
    assert!(user.seen().is_empty());
}

#[tokio::test]
async fn corrupt_registered_key_is_a_protocol_error_not_a_prompt() {
    let server = spawn_ssh(Options::default()).await.unwrap();
    let user = User::trusting();
    let mut p = params(server.addr);
    p.known_host_key = Some("isto não é uma chave".into());

    let error = connect(p, user.asker.clone()).await.unwrap_err();
    assert!(matches!(error, ConnectError::Protocol(_)), "{error:?}");
    assert_eq!(server.total_connections(), 0);
}
