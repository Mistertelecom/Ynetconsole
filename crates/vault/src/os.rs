use std::sync::Arc;

use keyring_core::{CredentialStore, Entry, Error};
use ynetconsole_core::Secret;

use crate::{SecretStore, VaultError};

const SERVICE: &str = "ynetconsole";

#[cfg(windows)]
fn description() -> &'static str {
    ynetconsole_core::pick(
        "Gerenciador de Credenciais do Windows",
        "Windows Credential Manager",
    )
}
#[cfg(target_os = "macos")]
fn description() -> &'static str {
    ynetconsole_core::pick("Keychain do macOS", "macOS Keychain")
}
#[cfg(target_os = "linux")]
fn description() -> &'static str {
    "Secret Service"
}

pub struct OsVault {
    store: Arc<CredentialStore>,
}

impl OsVault {
    pub fn new() -> Result<Self, VaultError> {
        #[cfg(windows)]
        let store: Arc<CredentialStore> =
            windows_native_keyring_store::Store::new().map_err(to_vault)?;
        #[cfg(target_os = "macos")]
        let store: Arc<CredentialStore> =
            apple_native_keyring_store::keychain::Store::new().map_err(to_vault)?;
        #[cfg(target_os = "linux")]
        let store: Arc<CredentialStore> =
            zbus_secret_service_keyring_store::Store::new().map_err(to_vault)?;
        Ok(Self { store })
    }

    fn entry(&self, key: &str) -> Result<Entry, VaultError> {
        // No Windows o padrão acompanha o perfil de domínio; aqui fica só na máquina.
        #[cfg(windows)]
        let modifiers = Some(std::collections::HashMap::from([("persistence", "Local")]));
        #[cfg(not(windows))]
        let modifiers: Option<std::collections::HashMap<&str, &str>> = None;

        match modifiers {
            Some(m) => Entry::new_in_store_with_modifiers(&self.store, SERVICE, key, &m),
            None => Entry::new_in_store(&self.store, SERVICE, key),
        }
        .map_err(to_vault)
    }
}

/// As mensagens do `keyring-core` descrevem a falha sem incluir o segredo.
fn to_vault(error: Error) -> VaultError {
    VaultError(error.to_string())
}

impl SecretStore for OsVault {
    fn set(&self, key: &str, secret: &Secret) -> Result<(), VaultError> {
        self.entry(key)?
            .set_password(secret.expose())
            .map_err(to_vault)
    }

    fn get(&self, key: &str) -> Result<Option<Secret>, VaultError> {
        match self.entry(key)?.get_password() {
            Ok(value) => Ok(Some(Secret::new(value))),
            Err(Error::NoEntry) => Ok(None),
            Err(e) => Err(to_vault(e)),
        }
    }

    fn delete(&self, key: &str) -> Result<(), VaultError> {
        match self.entry(key)?.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(e) => Err(to_vault(e)),
        }
    }

    fn description(&self) -> &'static str {
        description()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Grava no cofre real do usuário e apaga em seguida.
    /// Rodar à mão: `cargo test -p ynetconsole-vault -- --ignored`.
    #[test]
    #[ignore = "usa o cofre real do sistema"]
    fn round_trip_on_the_real_os_vault() {
        let vault = OsVault::new().unwrap();
        let key = "test:ynetconsole-round-trip";
        let secret = Secret::new("sénha ç 🔑 \"x\"");
        vault.set(key, &secret).unwrap();
        let read = vault.get(key).unwrap().unwrap();
        vault.delete(key).unwrap();
        assert_eq!(read.expose(), secret.expose());
        assert!(vault.get(key).unwrap().is_none());
        vault.delete(key).unwrap();
    }
}
