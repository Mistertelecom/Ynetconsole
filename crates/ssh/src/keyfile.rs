//! Leitura de chave privada (OpenSSH, PEM, PPK) sem nunca expor o conteúdo do arquivo.

use std::io::ErrorKind;
use std::path::Path;
use std::sync::Arc;

use russh::keys::{PrivateKey, decode_secret_key};
use tokio::io::AsyncReadExt as _;
use ynetconsole_core::{Secret, pick};
use ynetconsole_transport::ConnectError;

/// Chaves reais têm poucos KiB.
const MAX_KEY_FILE: u64 = 64 * 1024;

/// Resultado de abrir o arquivo da chave.
pub(crate) enum Loaded {
    Key(Arc<PrivateKey>),
    /// Cifrada e sem frase informada: o usuário precisa ser perguntado.
    /// Carrega o texto (ainda cifrado) para decodificar depois.
    NeedsPassphrase(String),
}

/// Texto do arquivo, sem validar.
pub(crate) async fn read(path: &Path) -> Result<String, ConnectError> {
    let failed = |error: std::io::Error| {
        ConnectError::KeyFile(match error.kind() {
            ErrorKind::NotFound => pick(
                "o arquivo da chave não foi encontrado",
                "the key file was not found",
            )
            .to_owned(),
            ErrorKind::PermissionDenied => pick(
                "sem permissão para ler o arquivo da chave",
                "no permission to read the key file",
            )
            .to_owned(),
            _ => pick(
                "não foi possível ler o arquivo da chave",
                "could not read the key file",
            )
            .to_owned(),
        })
    };
    let file = tokio::fs::File::open(path).await.map_err(failed)?;
    let mut bytes = Vec::new();
    file.take(MAX_KEY_FILE + 1)
        .read_to_end(&mut bytes)
        .await
        .map_err(failed)?;
    if bytes.len() as u64 > MAX_KEY_FILE {
        return Err(ConnectError::KeyFile(
            pick(
                "o arquivo é grande demais para ser uma chave privada",
                "the file is too large to be a private key",
            )
            .into(),
        ));
    }
    String::from_utf8(bytes).map_err(|_| {
        ConnectError::KeyFile(
            pick(
                "o arquivo não é uma chave privada de texto",
                "the file is not a text private key",
            )
            .into(),
        )
    })
}

/// Decodifica a chave. A derivação da frase é lenta de propósito, por isso
/// roda fora da tarefa assíncrona.
pub(crate) async fn decode(
    text: String,
    passphrase: Option<Secret>,
) -> Result<Loaded, ConnectError> {
    tokio::task::spawn_blocking(move || decode_blocking(text, passphrase.as_ref()))
        .await
        .map_err(|_| {
            ConnectError::KeyFile(
                pick(
                    "falha interna ao ler a chave",
                    "internal error while reading the key",
                )
                .into(),
            )
        })?
}

fn decode_blocking(text: String, passphrase: Option<&Secret>) -> Result<Loaded, ConnectError> {
    if text.trim().is_empty() {
        return Err(ConnectError::KeyFile(
            pick("o arquivo da chave está vazio", "the key file is empty").into(),
        ));
    }
    let passphrase = passphrase.filter(|p| !p.is_empty());
    match decode_secret_key(&text, passphrase.map(Secret::expose)) {
        Ok(key) => Ok(Loaded::Key(Arc::new(key))),
        Err(error) => {
            let encrypted =
                matches!(error, russh::keys::Error::KeyIsEncrypted) || looks_encrypted(&text);
            Err(match (encrypted, passphrase) {
                (true, None) => return Ok(Loaded::NeedsPassphrase(text)),
                (true, Some(_)) => ConnectError::KeyFile(
                    pick("frase secreta incorreta", "incorrect passphrase").into(),
                ),
                (false, _) => classify(&error),
            })
        }
    }
}

/// O formato diz que a chave é cifrada?
fn looks_encrypted(text: &str) -> bool {
    let upper = text.to_ascii_uppercase();
    if upper.contains("ENCRYPTED") {
        return true;
    }
    if upper.trim_start().starts_with("PUTTY-USER-KEY-FILE-") {
        return upper
            .lines()
            .find_map(|line| line.strip_prefix("ENCRYPTION:"))
            .is_some_and(|value| value.trim() != "NONE");
    }
    PrivateKey::from_openssh(text).is_ok_and(|key| key.is_encrypted())
}

fn classify(error: &russh::keys::Error) -> ConnectError {
    use russh::keys::Error as E;
    ConnectError::KeyFile(
        match error {
            E::UnsupportedKeyType { .. } | E::UnknownAlgorithm(_) => {
                pick("tipo de chave não suportado", "unsupported key type")
            }
            _ => pick(
                "o arquivo não é uma chave privada válida ou está corrompido",
                "the file is not a valid private key or is corrupted",
            ),
        }
        .to_owned(),
    )
}
