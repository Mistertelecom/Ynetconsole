//! Autenticação SSH: senha, keyboard-interactive e chave privada.
//!
//! Regra de ouro: no máximo UMA tentativa com a credencial informada.
//! Equipamentos de rede bloqueiam o IP depois de poucas falhas.

use std::sync::Arc;

use russh::client::{Handle, KeyboardInteractiveAuthResponse};
use russh::keys::{HashAlg, PrivateKey, PrivateKeyWithHashAlg};
use russh::{MethodKind, MethodSet};
use ynetconsole_core::{Secret, pick, tr};
use ynetconsole_transport::{Asker, Auth, ConnectError, ConnectParams, Prompt};

use crate::ask;
use crate::clock::Clock;
use crate::error::negotiation_error;
use crate::handler::ClientHandler;
use crate::keyfile::{self, Loaded};

/// Rodadas de keyboard-interactive aceitas antes de desistir.
const MAX_KEYBOARD_ROUNDS: usize = 8;

/// Chave privada já lida antes de abrir a conexão, quando possível.
pub(crate) enum PreparedAuth {
    Password,
    Key(Loaded),
}

/// Lê o arquivo da chave antes de tocar na rede: arquivo errado ou frase
/// incorreta não deve gastar uma conexão com o equipamento.
pub(crate) async fn prepare(params: &ConnectParams) -> Result<PreparedAuth, ConnectError> {
    match &params.auth {
        Auth::Password(_) => Ok(PreparedAuth::Password),
        Auth::PrivateKey { path, passphrase } => {
            let text = keyfile::read(path).await?;
            let loaded = keyfile::decode(text, passphrase.clone()).await?;
            Ok(PreparedAuth::Key(loaded))
        }
    }
}

pub(crate) struct AuthContext<'a> {
    pub(crate) params: &'a ConnectParams,
    pub(crate) asker: &'a Asker,
    pub(crate) clock: &'a Clock,
    pub(crate) prepared: PreparedAuth,
}

fn title(params: &ConnectParams) -> String {
    auth_title(&params.host)
}

fn auth_title(host: &str) -> String {
    tr!("Autenticação em {host}", "Authentication on {host}")
}

fn prompt(label: &str, echo: bool) -> Prompt {
    Prompt {
        label: label.to_owned(),
        echo,
    }
}

/// Autentica a sessão. Qualquer recusa do servidor vira `AuthFailed`.
pub(crate) async fn authenticate(
    handle: &mut Handle<ClientHandler>,
    ctx: AuthContext<'_>,
) -> Result<(), ConnectError> {
    let AuthContext {
        params,
        asker,
        clock,
        prepared,
    } = ctx;
    let mut user = params.username.clone();

    match (&params.auth, prepared) {
        (Auth::Password(saved), _) => {
            let mut password = saved.clone();
            let mut prompts = Vec::new();
            if user.is_empty() {
                prompts.push(prompt(pick("Usuário", "Username"), true));
            }
            if password.is_none() {
                prompts.push(prompt(pick("Senha", "Password"), false));
            }
            if !prompts.is_empty() {
                let mut answers = ask::input(asker, clock, title(params), String::new(), prompts)
                    .await?
                    .into_iter();
                if user.is_empty() {
                    user = answers
                        .next()
                        .map(|answer| answer.expose().trim().to_owned())
                        .unwrap_or_default();
                }
                if password.is_none() {
                    password = answers.next();
                }
            }
            if user.is_empty() {
                return Err(ConnectError::Cancelled);
            }
            let password = password.ok_or(ConnectError::Cancelled)?;
            password_login(handle, ctx_parts(params, asker, clock), &user, password).await
        }
        (Auth::PrivateKey { .. }, PreparedAuth::Key(loaded)) => {
            if user.is_empty() {
                let answers = ask::input(
                    asker,
                    clock,
                    title(params),
                    String::new(),
                    vec![prompt(pick("Usuário", "Username"), true)],
                )
                .await?;
                user = answers
                    .first()
                    .map(|answer| answer.expose().trim().to_owned())
                    .unwrap_or_default();
                if user.is_empty() {
                    return Err(ConnectError::Cancelled);
                }
            }
            let key = match loaded {
                Loaded::Key(key) => key,
                Loaded::NeedsPassphrase(text) => {
                    let answers = ask::input(
                        asker,
                        clock,
                        title(params),
                        pick(
                            "A chave privada está protegida por frase secreta.",
                            "The private key is protected by a passphrase.",
                        )
                        .to_owned(),
                        vec![prompt(pick("Frase secreta", "Passphrase"), false)],
                    )
                    .await?;
                    let passphrase = answers.into_iter().next();
                    match keyfile::decode(text, passphrase).await? {
                        Loaded::Key(key) => key,
                        // Frase vazia: o arquivo continua pedindo uma.
                        Loaded::NeedsPassphrase(_) => {
                            return Err(ConnectError::KeyFile(
                                pick("frase secreta incorreta", "incorrect passphrase").into(),
                            ));
                        }
                    }
                }
            };
            key_login(handle, params, &user, key).await
        }
        // `prepare` sempre acompanha o tipo de `auth`.
        (Auth::PrivateKey { .. }, PreparedAuth::Password) => Err(ConnectError::Protocol(
            pick(
                "estado de autenticação inconsistente",
                "inconsistent authentication state",
            )
            .into(),
        )),
    }
}

struct Parts<'a> {
    host: &'a str,
    asker: &'a Asker,
    clock: &'a Clock,
}

fn ctx_parts<'a>(params: &'a ConnectParams, asker: &'a Asker, clock: &'a Clock) -> Parts<'a> {
    Parts {
        host: &params.host,
        asker,
        clock,
    }
}

/// Senha: sonda os métodos com `none` (como o OpenSSH) e escolhe `password`
/// ou, se o servidor só tem keyboard-interactive, responde o prompt com a senha.
async fn password_login(
    handle: &mut Handle<ClientHandler>,
    parts: Parts<'_>,
    user: &str,
    password: Secret,
) -> Result<(), ConnectError> {
    let probe = handle
        .authenticate_none(user)
        .await
        .map_err(|e| negotiation_error(&e))?;
    let methods = match probe {
        russh::client::AuthResult::Success => return Ok(()),
        russh::client::AuthResult::Failure {
            remaining_methods, ..
        } => remaining_methods,
    };

    if offers(&methods, MethodKind::Password) || methods.is_empty() {
        let result = handle
            .authenticate_password(user, password.expose())
            .await
            .map_err(|e| negotiation_error(&e))?;
        return if result.success() {
            Ok(())
        } else {
            Err(ConnectError::AuthFailed)
        };
    }
    if offers(&methods, MethodKind::KeyboardInteractive) {
        return keyboard_interactive(handle, parts, user, password).await;
    }
    Err(ConnectError::AuthFailed)
}

fn offers(methods: &MethodSet, kind: MethodKind) -> bool {
    methods.contains(&kind)
}

async fn keyboard_interactive(
    handle: &mut Handle<ClientHandler>,
    parts: Parts<'_>,
    user: &str,
    password: Secret,
) -> Result<(), ConnectError> {
    let mut password = Some(password);
    let mut response = handle
        .authenticate_keyboard_interactive_start(user, None)
        .await
        .map_err(|e| negotiation_error(&e))?;

    for _ in 0..MAX_KEYBOARD_ROUNDS {
        let (name, instructions, prompts) = match response {
            KeyboardInteractiveAuthResponse::Success => return Ok(()),
            KeyboardInteractiveAuthResponse::Failure { .. } => {
                return Err(ConnectError::AuthFailed);
            }
            KeyboardInteractiveAuthResponse::InfoRequest {
                name,
                instructions,
                prompts,
            } => (name, instructions, prompts),
        };

        let answers: Vec<String> = match prompts.as_slice() {
            [] => Vec::new(),
            // O prompt único e sem eco é a senha: usa a salva, uma vez só.
            [only] if !only.echo && password.is_some() => password
                .take()
                .map(|secret| vec![secret.expose().to_owned()])
                .unwrap_or_default(),
            _ => {
                let questions = prompts
                    .iter()
                    .map(|p| Prompt {
                        label: p.prompt.trim().to_owned(),
                        echo: p.echo,
                    })
                    .collect();
                // O título é nosso: um salto não pode se passar pelo destino.
                let instructions = if name.trim().is_empty() {
                    instructions
                } else {
                    format!("{name}\n{instructions}").trim_end().to_owned()
                };
                let title = auth_title(parts.host);
                ask::input(parts.asker, parts.clock, title, instructions, questions)
                    .await?
                    .iter()
                    .map(|secret| secret.expose().to_owned())
                    .collect()
            }
        };
        response = handle
            .authenticate_keyboard_interactive_respond(answers)
            .await
            .map_err(|e| negotiation_error(&e))?;
    }
    Err(ConnectError::AuthFailed)
}

async fn key_login(
    handle: &mut Handle<ClientHandler>,
    params: &ConnectParams,
    user: &str,
    key: Arc<PrivateKey>,
) -> Result<(), ConnectError> {
    let hash = if key.algorithm().is_rsa() {
        rsa_hash(handle, params.legacy_algorithms).await?
    } else {
        None
    };
    let result = handle
        .authenticate_publickey(user, PrivateKeyWithHashAlg::new(key, hash))
        .await
        .map_err(|e| negotiation_error(&e))?;
    if result.success() {
        Ok(())
    } else {
        Err(ConnectError::AuthFailed)
    }
}

/// Hash da assinatura RSA: o melhor que o servidor anuncia; SHA-1 só no modo legado.
async fn rsa_hash(
    handle: &Handle<ClientHandler>,
    legacy: bool,
) -> Result<Option<HashAlg>, ConnectError> {
    let announced = handle
        .best_supported_rsa_hash()
        .await
        .map_err(|e| negotiation_error(&e))?;
    match announced {
        Some(Some(hash)) => Ok(Some(hash)),
        // O servidor só anuncia ssh-rsa (SHA-1).
        Some(None) if legacy => Ok(None),
        Some(None) => Err(ConnectError::Protocol(
            pick(
                "o equipamento só aceita chaves RSA com SHA-1; ative os algoritmos legados",
                "the device only accepts RSA keys with SHA-1; enable the legacy algorithms",
            )
            .into(),
        )),
        // Não anunciou nada (servidor antigo): SHA-1 só no modo legado.
        None if legacy => Ok(None),
        None => Ok(Some(HashAlg::Sha512)),
    }
}
