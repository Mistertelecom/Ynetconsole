//! O que uma sessão precisa do cadastro: acesso, chaves confiadas e histórico.

use ynetconsole_core::{AuthMethod, CoreError, Device, Secret};
use ynetconsole_db::history::{self, HistoryEntry, NewEntry};
use ynetconsole_db::known_hosts::{self, KnownHost};
use ynetconsole_db::{credentials, devices};

use crate::{Manager, Result, now_ms};

/// Dados para abrir uma sessão, com o segredo já lido do cofre.
/// Não é serializável: nunca vai ao frontend.
#[derive(Debug)]
pub struct ConnectionSpec {
    pub device: Device,
    pub username: String,
    pub auth_method: AuthMethod,
    pub private_key_path: Option<String>,
    /// Senha ou frase da chave; `None` quando não foi salva.
    pub secret: Option<Secret>,
    pub known_host_key: Option<String>,
}

impl Manager {
    pub async fn connection_spec(&self, device_id: &str) -> Result<ConnectionSpec> {
        let mut tx = self.db.read().await?;
        let device = devices::get(&mut tx, device_id)
            .await?
            .ok_or(CoreError::NotFound("Dispositivo"))?;
        let (username, auth_method, private_key_path, secret_key) = match &device.credential_id {
            Some(id) => {
                let credential = credentials::get(&mut tx, id)
                    .await?
                    .ok_or(CoreError::NotFound("Credencial"))?;
                (
                    credential.username,
                    credential.auth_method,
                    credential.private_key_path,
                    credential.has_secret.then(|| format!("credential:{id}")),
                )
            }
            None => (
                device.username.clone(),
                device.auth_method,
                device.private_key_path.clone(),
                device.has_secret.then(|| format!("device:{device_id}")),
            ),
        };
        let known_host_key = known_hosts::get(&mut tx, &device.host, device.port)
            .await?
            .map(|k| k.public_key);
        drop(tx);

        let secret = match secret_key {
            Some(key) => self.vault_call(move |v| v.get(&key)).await?,
            None => None,
        };
        Ok(ConnectionSpec {
            device,
            username,
            auth_method,
            private_key_path,
            secret,
            known_host_key,
        })
    }

    /// Registra a chave que o usuário aceitou.
    pub async fn trust_host(
        &self,
        host: &str,
        port: u16,
        algorithm: &str,
        public_key: &str,
        fingerprint: &str,
    ) -> Result<()> {
        let entry = KnownHost {
            host: host.to_owned(),
            port,
            algorithm: algorithm.to_owned(),
            public_key: public_key.to_owned(),
            fingerprint: fingerprint.to_owned(),
            created_at: now_ms(),
        };
        let _guard = self.write_lock.lock().await;
        let mut tx = self.db.write().await?;
        known_hosts::put(&mut tx, &entry).await?;
        Ok(tx.commit().await?)
    }

    pub async fn known_hosts(&self) -> Result<Vec<KnownHost>> {
        let mut tx = self.db.read().await?;
        Ok(known_hosts::list(&mut tx).await?)
    }

    pub async fn forget_host(&self, host: &str, port: u16) -> Result<()> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.db.write().await?;
        if !known_hosts::delete(&mut tx, host, port).await? {
            return Err(CoreError::NotFound("Chave").into());
        }
        Ok(tx.commit().await?)
    }

    pub async fn history_start(&self, device: &Device) -> Result<i64> {
        let entry = NewEntry {
            device_id: &device.id,
            device_name: &device.name,
            host: &device.host,
            port: device.port,
            protocol: device.protocol.as_str(),
            started_at: now_ms(),
        };
        let _guard = self.write_lock.lock().await;
        let mut tx = self.db.write().await?;
        let id = history::start(&mut tx, &entry).await?;
        tx.commit().await?;
        Ok(id)
    }

    pub async fn history_connected(&self, id: i64) -> Result<()> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.db.write().await?;
        history::connected(&mut tx, id, now_ms()).await?;
        Ok(tx.commit().await?)
    }

    pub async fn history_finish(&self, id: i64, outcome: &str, error: Option<&str>) -> Result<()> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.db.write().await?;
        history::finish(&mut tx, id, now_ms(), outcome, error).await?;
        Ok(tx.commit().await?)
    }

    pub async fn history(&self) -> Result<Vec<HistoryEntry>> {
        let mut tx = self.db.read().await?;
        Ok(history::list(&mut tx, 500).await?)
    }

    pub async fn clear_history(&self) -> Result<()> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.db.write().await?;
        history::clear(&mut tx).await?;
        Ok(tx.commit().await?)
    }
}
