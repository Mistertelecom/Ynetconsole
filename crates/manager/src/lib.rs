//! Casos de uso: valida, grava no banco e mantém o cofre coerente com ele.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use thiserror::Error;
use tokio::sync::Mutex;
use ynetconsole_core::{CoreError, Credential, Device, Group, Secret, Settings, pick, tr};
use ynetconsole_db::{
    Database, DbError, SqliteConnection, Tx, credentials, devices, groups, settings,
};
use ynetconsole_vault::{SharedVault, VaultError};

mod connection;
mod credential_service;
mod device_service;
mod group_service;
mod transfer;

pub use connection::ConnectionSpec;
pub use transfer::ImportSummary;
pub use ynetconsole_db::history::HistoryEntry;
pub use ynetconsole_db::known_hosts::KnownHost;

const SETTINGS_KEY: &str = "settings";

#[derive(Debug, Error)]
pub enum ManagerError {
    #[error(transparent)]
    Core(#[from] CoreError),
    #[error(transparent)]
    Db(DbError),
    #[error(transparent)]
    Vault(#[from] VaultError),
    #[error("{}", tr!("falha interna: {e}", "internal error: {e}", e = .0))]
    Internal(String),
}

impl From<DbError> for ManagerError {
    fn from(error: DbError) -> Self {
        if error.is_unique_violation() {
            Self::Core(CoreError::Conflict(
                pick(
                    "Já existe um item com esse nome",
                    "An item with that name already exists",
                )
                .into(),
            ))
        } else {
            Self::Db(error)
        }
    }
}

pub type Result<T> = std::result::Result<T, ManagerError>;

/// Tudo o que a tela principal precisa, lido de um só instante.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inventory {
    pub groups: Vec<Group>,
    pub devices: Vec<Device>,
    pub credentials: Vec<Credential>,
}

pub struct Manager {
    db: Database,
    vault: SharedVault,
    /// Banco e cofre não têm transação em comum: as escritas são serializadas.
    write_lock: Mutex<()>,
}

/// O que fazer com o item do cofre junto com a transação do banco.
enum SecretChange {
    Keep,
    Set(Secret),
    Delete,
}

impl Manager {
    pub fn new(db: Database, vault: SharedVault) -> Self {
        Self {
            db,
            vault,
            write_lock: Mutex::new(()),
        }
    }

    pub fn vault_description(&self) -> &'static str {
        self.vault.description()
    }

    pub async fn close(&self) {
        self.db.close().await;
    }

    pub async fn inventory(&self) -> Result<Inventory> {
        let mut tx = self.db.read().await?;
        Ok(Inventory {
            groups: groups::list(&mut tx).await?,
            devices: devices::list(&mut tx).await?,
            credentials: credentials::list(&mut tx).await?,
        })
    }

    pub async fn settings(&self) -> Result<Settings> {
        let mut tx = self.db.read().await?;
        read_settings(&mut tx).await
    }

    pub async fn save_settings(&self, value: Settings) -> Result<Settings> {
        let value = value.validated()?;
        let json =
            serde_json::to_string(&value).map_err(|e| ManagerError::Internal(e.to_string()))?;
        let _guard = self.write_lock.lock().await;
        let mut tx = self.db.write().await?;
        settings::put(&mut tx, SETTINGS_KEY, &json, now_ms()).await?;
        tx.commit().await?;
        Ok(value)
    }

    async fn vault_call<T: Send + 'static>(
        &self,
        call: impl FnOnce(&dyn ynetconsole_vault::SecretStore) -> std::result::Result<T, VaultError>
        + Send
        + 'static,
    ) -> Result<T> {
        let vault = Arc::clone(&self.vault);
        tokio::task::spawn_blocking(move || call(vault.as_ref()))
            .await
            .map_err(|e| ManagerError::Internal(e.to_string()))?
            .map_err(ManagerError::from)
    }

    /// Confirma a transação aplicando a mudança no cofre. Se qualquer lado
    /// falhar, o banco não muda e o cofre volta ao que era.
    async fn commit_with_secret(&self, tx: Tx, key: String, change: SecretChange) -> Result<()> {
        match change {
            SecretChange::Keep => Ok(tx.commit().await?),
            SecretChange::Set(secret) => {
                let read_key = key.clone();
                let previous = self.vault_call(move |v| v.get(&read_key)).await?;
                let write_key = key.clone();
                self.vault_call(move |v| v.set(&write_key, &secret)).await?;
                if let Err(error) = tx.commit().await {
                    let restore = self
                        .vault_call(move |v| match previous {
                            Some(old) => v.set(&key, &old),
                            None => v.delete(&key),
                        })
                        .await;
                    if let Err(e) = restore {
                        tracing::warn!(error = %e, "não foi possível restaurar o item do cofre");
                    }
                    return Err(error.into());
                }
                Ok(())
            }
            SecretChange::Delete => {
                tx.commit().await?;
                // O dado já saiu do banco: um item órfão no cofre não impede a operação.
                if let Err(e) = self.vault_call(move |v| v.delete(&key)).await {
                    tracing::warn!(error = %e, "item órfão ficou no cofre");
                }
                Ok(())
            }
        }
    }
}

async fn read_settings(conn: &mut SqliteConnection) -> Result<Settings> {
    let stored = settings::get(conn, SETTINGS_KEY).await?;
    Ok(stored
        .and_then(|json| serde_json::from_str::<Settings>(&json).ok())
        .and_then(|s| s.validated().ok())
        .unwrap_or_default())
}

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}
