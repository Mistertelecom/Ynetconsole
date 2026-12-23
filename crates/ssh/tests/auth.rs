//! Autenticação: senha, keyboard-interactive e chave privada.
#![allow(clippy::unwrap_used)]

mod common;

use common::{Script, Seen, User, params, read_until};
use russh::keys::ssh_key::{Algorithm, LineEnding, PrivateKey};
use tempfile::TempDir;
use ynetconsole_core::Secret;
use ynetconsole_ssh::connect;
use ynetconsole_testserver::{Options, Server, generate_ed25519, public_openssh, spawn_ssh};
use ynetconsole_transport::{Auth, ConnectError, ConnectParams};

fn trusting_script(inputs: Vec<Vec<&'static str>>) -> Script {
    Script {
        trust_host_key: true,
        inputs,
        ..Script::default()
    }
}

#[tokio::test]
async fn wrong_saved_password_fails_once_without_retry() {
    let server = spawn_ssh(Options::default()).await.unwrap();
    let user = User::trusting();
    let mut p = params(server.addr);
    p.auth = Auth::Password(Some(Secret::new("errada")));

    let error = connect(p, user.asker.clone()).await.unwrap_err();
    assert_eq!(error, ConnectError::AuthFailed);
    assert_eq!(server.password_attempts(), 1);
    assert_eq!(server.total_connections(), 1);
    // A senha salva nunca é perguntada de novo.
    assert!(user.seen().iter().all(|s| matches!(s, Seen::HostKey(_))));
}

#[tokio::test]
async fn wrong_user_also_fails_once() {
    let server = spawn_ssh(Options::default()).await.unwrap();
    let user = User::trusting();
    let mut p = params(server.addr);
    p.username = "outro".into();

    let error = connect(p, user.asker.clone()).await.unwrap_err();
    assert_eq!(error, ConnectError::AuthFailed);
    assert_eq!(server.password_attempts(), 1);
}

#[tokio::test]
async fn missing_password_is_asked_once() {
    let server = spawn_ssh(Options::default()).await.unwrap();
    let user = User::new(trusting_script(vec![vec!["lab"]]));
    let mut p = params(server.addr);
    p.auth = Auth::Password(None);

    let mut link = connect(p, user.asker.clone()).await.unwrap();
    read_until(&mut link, "lab> ").await;

    let seen = user.seen();
    let Seen::Input { prompts, .. } = &seen[1] else {
        panic!("{seen:?}");
    };
    assert_eq!(prompts.len(), 1);
    assert!(!prompts[0].echo);
    assert_eq!(server.password_attempts(), 1);
}

#[tokio::test]
async fn typed_wrong_password_is_one_attempt() {
    let server = spawn_ssh(Options::default()).await.unwrap();
    let user = User::new(trusting_script(vec![vec!["nao"]]));
    let mut p = params(server.addr);
    p.auth = Auth::Password(None);

    let error = connect(p, user.asker.clone()).await.unwrap_err();
    assert_eq!(error, ConnectError::AuthFailed);
    assert_eq!(server.password_attempts(), 1);
}

#[tokio::test]
async fn cancelling_the_password_prompt_cancels_the_connection() {
    let server = spawn_ssh(Options::default()).await.unwrap();
    let user = User::new(trusting_script(vec![]));
    let mut p = params(server.addr);
    p.auth = Auth::Password(None);

    let error = connect(p, user.asker.clone()).await.unwrap_err();
    assert_eq!(error, ConnectError::Cancelled);
    assert_eq!(server.password_attempts(), 0);
}

#[tokio::test]
async fn empty_username_and_missing_password_are_asked_together() {
    let server = spawn_ssh(Options::default()).await.unwrap();
    let user = User::new(trusting_script(vec![vec!["lab", "lab"]]));
    let mut p = params(server.addr);
    p.username = String::new();
    p.auth = Auth::Password(None);

    let mut link = connect(p, user.asker.clone()).await.unwrap();
    read_until(&mut link, "lab> ").await;

    let seen = user.seen();
    let Seen::Input { prompts, .. } = &seen[1] else {
        panic!("{seen:?}");
    };
    assert_eq!(prompts.len(), 2);
    assert!(prompts[0].echo, "usuário aparece na tela");
    assert!(!prompts[1].echo, "senha não");
    assert_eq!(seen.len(), 2, "uma única pergunta para os dois");
}

#[tokio::test]
async fn empty_username_with_saved_password_asks_only_the_user() {
    let server = spawn_ssh(Options::default()).await.unwrap();
    let user = User::new(trusting_script(vec![vec!["lab"]]));
    let mut p = params(server.addr);
    p.username = String::new();

    let mut link = connect(p, user.asker.clone()).await.unwrap();
    read_until(&mut link, "lab> ").await;
    let seen = user.seen();
    let Seen::Input { prompts, .. } = &seen[1] else {
        panic!("{seen:?}");
    };
    assert_eq!(prompts.len(), 1);
    assert!(prompts[0].echo);
}

fn keyboard_only() -> Options {
    Options {
        keyboard_interactive_only: true,
        ..Options::default()
    }
}

#[tokio::test]
async fn keyboard_interactive_uses_the_saved_password_silently() {
    let server = spawn_ssh(keyboard_only()).await.unwrap();
    let user = User::trusting();

    let mut link = connect(params(server.addr), user.asker.clone())
        .await
        .unwrap();
    read_until(&mut link, "lab> ").await;
    assert_eq!(server.password_attempts(), 1);
    assert!(user.seen().iter().all(|s| matches!(s, Seen::HostKey(_))));
}

#[tokio::test]
async fn keyboard_interactive_wrong_password_is_one_attempt() {
    let server = spawn_ssh(keyboard_only()).await.unwrap();
    let user = User::trusting();
    let mut p = params(server.addr);
    p.auth = Auth::Password(Some(Secret::new("errada")));

    let error = connect(p, user.asker.clone()).await.unwrap_err();
    assert_eq!(error, ConnectError::AuthFailed);
    assert_eq!(server.password_attempts(), 1);
}

#[tokio::test]
async fn keyboard_interactive_other_prompts_go_to_the_user() {
    let server = spawn_ssh(Options {
        keyboard_interactive_only: true,
        keyboard_interactive_code: Some("424242".into()),
        ..Options::default()
    })
    .await
    .unwrap();
    let user = User::new(trusting_script(vec![vec!["424242"]]));

    let mut link = connect(params(server.addr), user.asker.clone())
        .await
        .unwrap();
    read_until(&mut link, "lab> ").await;

    let seen = user.seen();
    let Seen::Input { prompts, .. } = &seen[1] else {
        panic!("{seen:?}");
    };
    assert_eq!(prompts.len(), 1);
    assert_eq!(prompts[0].label, "Código:");
    assert!(prompts[0].echo);
}

#[tokio::test]
async fn keyboard_interactive_wrong_code_fails() {
    let server = spawn_ssh(Options {
        keyboard_interactive_only: true,
        keyboard_interactive_code: Some("424242".into()),
        ..Options::default()
    })
    .await
    .unwrap();
    let user = User::new(trusting_script(vec![vec!["000000"]]));

    let error = connect(params(server.addr), user.asker.clone())
        .await
        .unwrap_err();
    assert_eq!(error, ConnectError::AuthFailed);
}

// ---- chave privada ----

struct KeyFixture {
    dir: TempDir,
    key: PrivateKey,
}

impl KeyFixture {
    fn ed25519() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
            key: generate_ed25519().unwrap(),
        }
    }

    fn authorized(&self) -> String {
        public_openssh(&self.key).unwrap()
    }

    fn write(&self, name: &str, key: &PrivateKey) -> std::path::PathBuf {
        let path = self.dir.path().join(name);
        std::fs::write(&path, key.to_openssh(LineEnding::LF).unwrap().as_bytes()).unwrap();
        path
    }

    fn plain(&self) -> std::path::PathBuf {
        self.write("id_plain", &self.key)
    }

    fn encrypted(&self, passphrase: &str) -> std::path::PathBuf {
        let encrypted = self
            .key
            .encrypt(&mut rand::rng(), passphrase.as_bytes())
            .unwrap();
        self.write("id_enc", &encrypted)
    }
}

async fn key_server(fixture: &KeyFixture) -> Server {
    spawn_ssh(Options {
        password: None,
        authorized_keys: vec![fixture.authorized()],
        ..Options::default()
    })
    .await
    .unwrap()
}

fn key_params(server: &Server, path: std::path::PathBuf, pass: Option<&str>) -> ConnectParams {
    let mut p = params(server.addr);
    p.auth = Auth::PrivateKey {
        path,
        passphrase: pass.map(Secret::new),
    };
    p
}

#[tokio::test]
async fn private_key_without_passphrase() {
    let fixture = KeyFixture::ed25519();
    let server = key_server(&fixture).await;
    let user = User::trusting();

    let mut link = connect(
        key_params(&server, fixture.plain(), None),
        user.asker.clone(),
    )
    .await
    .unwrap();
    read_until(&mut link, "lab> ").await;
    assert_eq!(server.key_attempts(), 1);
    assert_eq!(server.password_attempts(), 0);
}

#[tokio::test]
async fn encrypted_private_key_with_given_passphrase_does_not_ask() {
    let fixture = KeyFixture::ed25519();
    let server = key_server(&fixture).await;
    let user = User::trusting();
    let path = fixture.encrypted("segredo");

    let mut link = connect(
        key_params(&server, path, Some("segredo")),
        user.asker.clone(),
    )
    .await
    .unwrap();
    read_until(&mut link, "lab> ").await;
    assert!(user.seen().iter().all(|s| matches!(s, Seen::HostKey(_))));
}

#[tokio::test]
async fn encrypted_private_key_without_passphrase_asks_for_it() {
    let fixture = KeyFixture::ed25519();
    let server = key_server(&fixture).await;
    let user = User::new(trusting_script(vec![vec!["segredo"]]));
    let path = fixture.encrypted("segredo");

    let mut link = connect(key_params(&server, path, None), user.asker.clone())
        .await
        .unwrap();
    read_until(&mut link, "lab> ").await;

    let seen = user.seen();
    let Seen::Input { prompts, .. } = &seen[1] else {
        panic!("{seen:?}");
    };
    assert_eq!(prompts.len(), 1);
    assert!(!prompts[0].echo);
}

#[tokio::test]
async fn wrong_passphrase_fails_before_touching_the_network() {
    let fixture = KeyFixture::ed25519();
    let server = key_server(&fixture).await;
    let user = User::silent();
    let path = fixture.encrypted("segredo");

    let error = connect(
        key_params(&server, path, Some("errada")),
        user.asker.clone(),
    )
    .await
    .unwrap_err();
    let ConnectError::KeyFile(message) = &error else {
        panic!("{error:?}");
    };
    assert!(message.contains("frase"), "{message}");
    assert_eq!(server.total_connections(), 0);
}

#[tokio::test]
async fn wrong_typed_passphrase_is_a_key_file_error_without_login_attempt() {
    let fixture = KeyFixture::ed25519();
    let server = key_server(&fixture).await;
    let user = User::new(trusting_script(vec![vec!["errada"]]));
    let path = fixture.encrypted("segredo");

    let error = connect(key_params(&server, path, None), user.asker.clone())
        .await
        .unwrap_err();
    assert!(matches!(error, ConnectError::KeyFile(_)), "{error:?}");
    assert_eq!(server.key_attempts(), 0);
}

#[tokio::test]
async fn key_not_authorized_fails_once() {
    let fixture = KeyFixture::ed25519();
    let server = key_server(&fixture).await;
    let stranger = KeyFixture::ed25519();
    let user = User::trusting();

    let error = connect(
        key_params(&server, stranger.plain(), None),
        user.asker.clone(),
    )
    .await
    .unwrap_err();
    assert_eq!(error, ConnectError::AuthFailed);
}

#[tokio::test]
async fn missing_and_garbage_key_files_report_without_leaking_content() {
    let fixture = KeyFixture::ed25519();
    let server = key_server(&fixture).await;
    let user = User::silent();

    let missing = fixture.dir.path().join("nao-existe");
    let error = connect(key_params(&server, missing, None), user.asker.clone())
        .await
        .unwrap_err();
    assert!(matches!(error, ConnectError::KeyFile(_)), "{error:?}");

    let garbage = fixture.dir.path().join("lixo");
    std::fs::write(&garbage, "SEGREDO-NO-ARQUIVO nada de chave aqui").unwrap();
    let error = connect(key_params(&server, garbage, None), user.asker.clone())
        .await
        .unwrap_err();
    let ConnectError::KeyFile(message) = &error else {
        panic!("{error:?}");
    };
    assert!(!message.contains("SEGREDO"), "{message}");
    assert!(!error.to_string().contains("SEGREDO"));

    let empty = fixture.dir.path().join("vazio");
    std::fs::write(&empty, "").unwrap();
    let error = connect(key_params(&server, empty, None), user.asker.clone())
        .await
        .unwrap_err();
    assert!(matches!(error, ConnectError::KeyFile(_)), "{error:?}");
    assert_eq!(server.total_connections(), 0);
}

#[tokio::test]
async fn pem_pkcs8_key_is_accepted() {
    let fixture = KeyFixture::ed25519();
    let server = key_server(&fixture).await;
    let user = User::trusting();
    let path = fixture.dir.path().join("id_pem");
    let mut pem = Vec::new();
    russh::keys::encode_pkcs8_pem(&fixture.key, &mut pem).unwrap();
    std::fs::write(&path, pem).unwrap();

    let mut link = connect(key_params(&server, path, None), user.asker.clone())
        .await
        .unwrap();
    read_until(&mut link, "lab> ").await;
}

#[tokio::test]
async fn rsa_key_signs_with_sha2() {
    let rsa = PrivateKey::random(&mut rand::rng(), Algorithm::Rsa { hash: None }).unwrap();
    let fixture = KeyFixture {
        dir: tempfile::tempdir().unwrap(),
        key: rsa,
    };
    let server = key_server(&fixture).await;
    let user = User::trusting();

    // Modo seguro: só funciona se o hash sha2 anunciado pelo servidor for usado.
    let mut link = connect(
        key_params(&server, fixture.plain(), None),
        user.asker.clone(),
    )
    .await
    .unwrap();
    read_until(&mut link, "lab> ").await;
    assert_eq!(server.key_attempts(), 1);
}
