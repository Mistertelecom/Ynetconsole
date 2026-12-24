use ynetconsole_core::{AuthMethod, CoreError, Device, DeviceInput, Protocol, pick, tr};
use ynetconsole_db::{SqliteConnection, credentials, devices, groups};

use crate::{Manager, Result, SecretChange, new_id, now_ms};

fn secret_key(device_id: &str) -> String {
    format!("device:{device_id}")
}

/// Saltos SSH em sequência até um dispositivo.
pub(crate) const MAX_JUMPS: usize = 4;

/// Confere que `jump_id` serve de salto para `device_id` (`None`: ainda sem id):
/// existe, é SSH e a cadeia dele não volta ao próprio dispositivo.
pub(crate) async fn check_jump(
    conn: &mut SqliteConnection,
    device_id: Option<&str>,
    jump_id: &str,
) -> Result<()> {
    let refuse = |message: String| Err(CoreError::validation("jumpDeviceId", message).into());
    let mut next = Some(jump_id.to_owned());
    let mut hops = 0;
    while let Some(id) = next {
        if device_id == Some(id.as_str()) {
            return refuse(
                pick(
                    "O salto passa pelo próprio dispositivo: escolha outro",
                    "The jump goes through this same device: choose another one",
                )
                .into(),
            );
        }
        hops += 1;
        if hops > MAX_JUMPS {
            return refuse(tr!(
                "São no máximo {MAX_JUMPS} saltos SSH em sequência",
                "At most {MAX_JUMPS} SSH jumps in a row"
            ));
        }
        let Some(jump) = devices::get(conn, &id).await? else {
            return refuse(
                pick(
                    "O dispositivo de salto não existe mais",
                    "The jump device no longer exists",
                )
                .into(),
            );
        };
        if jump.protocol != Protocol::Ssh {
            return refuse(tr!(
                "{name} não serve de salto: usa Telnet, e o salto precisa ser SSH",
                "{name} cannot be a jump: it uses Telnet, and the jump must be SSH",
                name = jump.name
            ));
        }
        next = jump.jump_device_id;
    }
    Ok(())
}

/// Até três nomes, e quantos ficaram de fora.
fn some_names(names: &[String]) -> String {
    let shown = names.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
    match names.len().saturating_sub(3) {
        0 => shown,
        rest => format!("{shown} +{rest}"),
    }
}

/// Confere as referências e alinha o método de autenticação com a credencial.
async fn resolve_references(conn: &mut SqliteConnection, input: &mut DeviceInput) -> Result<()> {
    if let Some(group_id) = &input.group_id {
        let known = groups::list(conn).await?.iter().any(|g| &g.id == group_id);
        if !known {
            return Err(CoreError::validation(
                "groupId",
                pick("Grupo não existe mais", "The group no longer exists"),
            )
            .into());
        }
    }
    if let Some(credential_id) = &input.credential_id {
        let credential = credentials::get(conn, credential_id)
            .await?
            .ok_or_else(|| {
                CoreError::validation(
                    "credentialId",
                    pick(
                        "Credencial não existe mais",
                        "The credential no longer exists",
                    ),
                )
            })?;
        if input.protocol == Protocol::Telnet && credential.auth_method == AuthMethod::PrivateKey {
            return Err(CoreError::validation(
                "credentialId",
                pick(
                    "Telnet não usa chave privada: escolha uma credencial de senha",
                    "Telnet does not use a private key: choose a password credential",
                ),
            )
            .into());
        }
        input.auth_method = credential.auth_method;
    }
    Ok(())
}

async fn existing(conn: &mut SqliteConnection, id: &str) -> Result<Device> {
    Ok(devices::get(conn, id)
        .await?
        .ok_or(CoreError::NotFound("Dispositivo"))?)
}

impl Manager {
    pub async fn create_device(&self, input: DeviceInput) -> Result<Device> {
        let mut input = input.validated()?;
        let _guard = self.write_lock.lock().await;
        let mut tx = self.db.write().await?;
        resolve_references(&mut tx, &mut input).await?;
        if let Some(jump) = &input.jump_device_id {
            check_jump(&mut tx, None, jump).await?;
        }

        let id = new_id();
        let secret = input.password.take();
        devices::insert(&mut tx, &id, &input, secret.is_some(), now_ms()).await?;
        let device = existing(&mut tx, &id).await?;
        let change = secret.map_or(SecretChange::Keep, SecretChange::Set);
        self.commit_with_secret(tx, secret_key(&id), change).await?;
        Ok(device)
    }

    pub async fn update_device(&self, id: &str, input: DeviceInput) -> Result<Device> {
        let mut input = input.validated()?;
        let _guard = self.write_lock.lock().await;
        let mut tx = self.db.write().await?;
        let old = existing(&mut tx, id).await?;
        resolve_references(&mut tx, &mut input).await?;
        if let Some(jump) = &input.jump_device_id {
            check_jump(&mut tx, Some(id), jump).await?;
        }
        if input.protocol != Protocol::Ssh {
            let behind = devices::behind(&mut tx, id).await?;
            if !behind.is_empty() {
                return Err(CoreError::validation(
                    "protocol",
                    tr!(
                        "Este dispositivo é o salto SSH de {names}: precisa continuar em SSH",
                        "This device is the SSH jump for {names}: it must stay on SSH",
                        names = some_names(&behind)
                    ),
                )
                .into());
            }
        }

        // Senha e frase de chave não se aproveitam uma da outra.
        let discard_old = input.clear_password
            || input.credential_id.is_some()
            || input.auth_method != old.auth_method;
        let change = match input.password.take() {
            Some(secret) => SecretChange::Set(secret),
            None if discard_old && old.has_secret => SecretChange::Delete,
            None => SecretChange::Keep,
        };
        let has_secret = match change {
            SecretChange::Set(_) => true,
            SecretChange::Delete => false,
            SecretChange::Keep => old.has_secret,
        };
        devices::update(&mut tx, id, &input, has_secret, now_ms()).await?;
        let device = existing(&mut tx, id).await?;
        self.commit_with_secret(tx, secret_key(id), change).await?;
        Ok(device)
    }

    pub async fn delete_device(&self, id: &str) -> Result<()> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.db.write().await?;
        let behind = devices::behind(&mut tx, id).await?;
        if !behind.is_empty() {
            return Err(CoreError::Conflict(tr!(
                "Este dispositivo é o salto SSH de {names}. Troque o salto deles antes de excluir.",
                "This device is the SSH jump for {names}. Change their jump before deleting.",
                names = some_names(&behind)
            ))
            .into());
        }
        if !devices::delete(&mut tx, id).await? {
            return Err(CoreError::NotFound("Dispositivo").into());
        }
        self.commit_with_secret(tx, secret_key(id), SecretChange::Delete)
            .await
    }

    /// Copia o cadastro, inclusive a senha própria, que continua só no cofre.
    pub async fn duplicate_device(&self, id: &str) -> Result<Device> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.db.write().await?;
        let source = existing(&mut tx, id).await?;

        let suffix = pick(" (cópia)", " (copy)");
        let mut name: String = source
            .name
            .chars()
            .take(100 - suffix.chars().count())
            .collect();
        name.push_str(suffix);

        let secret = if source.has_secret {
            let key = secret_key(id);
            self.vault_call(move |v| v.get(&key)).await?
        } else {
            None
        };
        let input = DeviceInput {
            group_id: source.group_id,
            credential_id: source.credential_id,
            name,
            host: source.host,
            port: source.port.into(),
            protocol: source.protocol,
            username: source.username,
            auth_method: source.auth_method,
            private_key_path: source.private_key_path,
            password: None,
            clear_password: false,
            description: source.description,
            vendor: source.vendor,
            model: source.model,
            tags: source.tags,
            color: source.color,
            connect_timeout_secs: source.connect_timeout_secs,
            keepalive_secs: source.keepalive_secs,
            host_key_policy: source.host_key_policy,
            terminal_type: source.terminal_type,
            charset: source.charset,
            legacy_ssh: source.legacy_ssh,
            jump_device_id: source.jump_device_id,
        };
        let copy_id = new_id();
        devices::insert(&mut tx, &copy_id, &input, secret.is_some(), now_ms()).await?;
        let device = existing(&mut tx, &copy_id).await?;
        let change = secret.map_or(SecretChange::Keep, SecretChange::Set);
        self.commit_with_secret(tx, secret_key(&copy_id), change)
            .await?;
        Ok(device)
    }

    pub async fn move_device(&self, id: &str, group_id: Option<&str>) -> Result<()> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.db.write().await?;
        if let Some(group_id) = group_id
            && !groups::list(&mut tx)
                .await?
                .iter()
                .any(|g| g.id == group_id)
        {
            return Err(CoreError::NotFound("Grupo").into());
        }
        if !devices::set_group(&mut tx, id, group_id, now_ms()).await? {
            return Err(CoreError::NotFound("Dispositivo").into());
        }
        Ok(tx.commit().await?)
    }

    pub async fn set_favorite(&self, id: &str, favorite: bool) -> Result<()> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.db.write().await?;
        existing(&mut tx, id).await?;
        devices::set_favorite(&mut tx, id, favorite, now_ms()).await?;
        Ok(tx.commit().await?)
    }
}
