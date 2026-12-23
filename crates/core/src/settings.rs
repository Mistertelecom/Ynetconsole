use serde::{Deserialize, Serialize};

use crate::{Result, validate};

/// Valores usados para preencher o cadastro de um dispositivo novo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub default_username: String,
    pub default_connect_timeout_secs: u32,
    pub default_keepalive_secs: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            default_username: String::new(),
            default_connect_timeout_secs: 15,
            default_keepalive_secs: 30,
        }
    }
}

impl Settings {
    pub fn validated(mut self) -> Result<Self> {
        self.default_username = validate::line(
            "defaultUsername",
            "Usuário padrão",
            &self.default_username,
            128,
        )?;
        validate::range(
            "defaultConnectTimeoutSecs",
            "Timeout padrão (s)",
            self.default_connect_timeout_secs,
            1,
            600,
        )?;
        validate::range(
            "defaultKeepaliveSecs",
            "Keepalive padrão (s)",
            self.default_keepalive_secs,
            0,
            3600,
        )?;
        Ok(self)
    }
}
