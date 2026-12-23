use ynetconsole_core::{AuthMethod, CoreError, Credential, CredentialInput, Protocol, pick, tr};
use ynetconsole_db::{SqliteConnection, credentials, devices};

use crate::{Manager, Result, SecretChange, new_id, now_ms};

fn secret_key(credential_id: &str) -> String {
    format!("credential:{credential_id}")
}

async fn existing(conn: &mut SqliteConnection, id: &str) -> Result<Credential> {
    Ok(credentials::get(conn, id)
        .await?
        .ok_or(CoreError::NotFound("Credencial"))?)
}

impl Manager {
    pub async fn create_credential(&self, input: CredentialInput) -> Result<Credential> {
        let mut input = input.validated()?;
        let _guard = self.write_lock.lock().await;
        let mut tx = self.db.write().await?;
        let id = new_id();
        let secret = input.password.take();
        credentials::insert(&mut tx, &id, &input, secret.is_some(), now_ms()).await?;
        let credential = existing(&mut tx, &id).await?;
        let change = secret.map_or(SecretChange::Keep, SecretChange::Set);
        self.commit_with_secret(tx, secret_key(&id), change).await?;
        Ok(credential)
    }

    pub async fn update_credential(&self, id: &str, input: CredentialInput) -> Result<Credential> {
        let mut input = input.validated()?;
        let _guard = self.write_lock.lock().await;
        let mut tx = self.db.write().await?;
        let old = existing(&mut tx, id).await?;

        let method_changed = input.auth_method != old.auth_method;
        if method_changed && input.auth_method == AuthMethod::PrivateKey {
            let telnet = devices::list(&mut tx)
                .await?
                .iter()
                .filter(|d| d.credential_id.as_deref() == Some(id))
                .any(|d| d.protocol == Protocol::Telnet);
            if telnet {
                return Err(CoreError::validation(
                    "authMethod",
                    pick(
                        "Há dispositivos Telnet usando esta credencial, e Telnet só usa senha",
                        "There are Telnet devices using this credential, and Telnet only uses passwords",
                    ),
                )
                .into());
            }
        }

        let change = match input.password.take() {
            Some(secret) => SecretChange::Set(secret),
            None if (input.clear_password || method_changed) && old.has_secret => {
                SecretChange::Delete
            }
            None => SecretChange::Keep,
        };
        let has_secret = match change {
            SecretChange::Set(_) => true,
            SecretChange::Delete => false,
            SecretChange::Keep => old.has_secret,
        };
        let now = now_ms();
        credentials::update(&mut tx, id, &input, has_secret, now).await?;
        if method_changed {
            devices::sync_auth_method(&mut tx, id, input.auth_method, now).await?;
        }
        let credential = existing(&mut tx, id).await?;
        self.commit_with_secret(tx, secret_key(id), change).await?;
        Ok(credential)
    }

    pub async fn delete_credential(&self, id: &str) -> Result<()> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.db.write().await?;
        let credential = existing(&mut tx, id).await?;
        if credential.device_count > 0 {
            return Err(CoreError::Conflict(tr!(
                "Credencial em uso por {n} dispositivo(s). Troque o acesso deles antes de excluir.",
                "Credential in use by {n} device(s). Change their access before deleting.",
                n = credential.device_count
            ))
            .into());
        }
        credentials::delete(&mut tx, id).await?;
        self.commit_with_secret(tx, secret_key(id), SecretChange::Delete)
            .await
    }
}
