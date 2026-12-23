//! Cofre de segredos. A implementação de produção usa o cofre do sistema
//! operacional; não existe alternativa em arquivo nem em texto puro.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use thiserror::Error;
use ynetconsole_core::{Secret, tr};

mod os;

pub use os::OsVault;

#[derive(Debug, Error)]
#[error("{}", tr!("cofre de senhas do sistema indisponível: {e}", "system password vault unavailable: {e}", e = .0))]
pub struct VaultError(pub String);

/// Operações bloqueantes: chame fora do executor assíncrono.
pub trait SecretStore: Send + Sync {
    fn set(&self, key: &str, secret: &Secret) -> Result<(), VaultError>;
    /// `Ok(None)` quando não há item com essa chave.
    fn get(&self, key: &str) -> Result<Option<Secret>, VaultError>;
    /// Apagar uma chave que não existe não é erro.
    fn delete(&self, key: &str) -> Result<(), VaultError>;
    /// Nome do cofre, para a tela de configurações.
    fn description(&self) -> &'static str;
}

pub type SharedVault = Arc<dyn SecretStore>;

/// Cofre em memória, só para testes.
#[derive(Default)]
pub struct MemoryVault {
    items: Mutex<HashMap<String, Secret>>,
}

impl MemoryVault {
    pub fn keys(&self) -> Vec<String> {
        let mut keys: Vec<_> = self.lock().keys().cloned().collect();
        keys.sort();
        keys
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Secret>> {
        self.items.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl SecretStore for MemoryVault {
    fn set(&self, key: &str, secret: &Secret) -> Result<(), VaultError> {
        self.lock().insert(key.to_owned(), secret.clone());
        Ok(())
    }

    fn get(&self, key: &str) -> Result<Option<Secret>, VaultError> {
        Ok(self.lock().get(key).cloned())
    }

    fn delete(&self, key: &str) -> Result<(), VaultError> {
        self.lock().remove(key);
        Ok(())
    }

    fn description(&self) -> &'static str {
        ynetconsole_core::pick("Memória (somente testes)", "Memory (tests only)")
    }
}
