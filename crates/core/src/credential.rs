use serde::{Deserialize, Serialize};

use crate::{AuthMethod, Result, Secret, device, pick, validate};

/// Credencial compartilhada entre dispositivos. O segredo fica no cofre do SO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Credential {
    pub id: String,
    pub name: String,
    pub username: String,
    pub auth_method: AuthMethod,
    pub private_key_path: Option<String>,
    pub has_secret: bool,
    /// Quantos dispositivos apontam para ela.
    pub device_count: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CredentialInput {
    pub name: String,
    pub username: String,
    pub auth_method: AuthMethod,
    pub private_key_path: Option<String>,
    /// Senha ou frase da chave. `None` mantém a atual.
    pub password: Option<Secret>,
    #[serde(default)]
    pub clear_password: bool,
}

impl CredentialInput {
    pub fn validated(mut self) -> Result<Self> {
        self.name = validate::required_line(
            "name",
            pick("Nome da credencial", "Credential name"),
            &self.name,
            64,
        )?;
        self.username =
            validate::required_line("username", pick("Usuário", "Username"), &self.username, 128)?;
        self.private_key_path =
            device::private_key_path(self.auth_method, self.private_key_path.as_deref())?;
        self.password = validate::secret(self.password)?;
        Ok(self)
    }
}
