use serde::{Deserialize, Serialize};

use crate::{CoreError, Result, Secret, pick, validate};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    Ssh,
    Telnet,
}

impl Protocol {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ssh => "ssh",
            Self::Telnet => "telnet",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "ssh" => Some(Self::Ssh),
            "telnet" => Some(Self::Telnet),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthMethod {
    Password,
    PrivateKey,
}

impl AuthMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Password => "password",
            Self::PrivateKey => "private_key",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "password" => Some(Self::Password),
            "private_key" => Some(Self::PrivateKey),
            _ => None,
        }
    }
}

/// Como tratar a chave do servidor SSH. Não existe opção de "aceitar qualquer uma".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HostKeyPolicy {
    /// Pergunta na primeira conexão; bloqueia se a chave mudar.
    Ask,
    /// Só conecta em chave já registrada.
    Strict,
}

impl HostKeyPolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::Strict => "strict",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "ask" => Some(Self::Ask),
            "strict" => Some(Self::Strict),
            _ => None,
        }
    }
}

pub const TERMINAL_TYPES: [&str; 5] = ["xterm-256color", "xterm", "vt100", "vt220", "ansi"];
pub const CHARSETS: [&str; 3] = ["utf-8", "iso-8859-1", "windows-1252"];

/// Dispositivo como é devolvido ao frontend. Nunca leva segredo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub group_id: Option<String>,
    pub credential_id: Option<String>,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub protocol: Protocol,
    pub username: String,
    pub auth_method: AuthMethod,
    pub private_key_path: Option<String>,
    pub has_secret: bool,
    pub description: String,
    pub vendor: String,
    pub model: String,
    pub tags: Vec<String>,
    pub color: Option<String>,
    pub connect_timeout_secs: u32,
    pub keepalive_secs: u32,
    pub host_key_policy: HostKeyPolicy,
    pub terminal_type: String,
    pub charset: String,
    /// Aceita algoritmos SSH antigos (SHA-1, CBC, DH group1) neste dispositivo.
    pub legacy_ssh: bool,
    /// Dispositivo SSH por dentro do qual este é alcançado.
    pub jump_device_id: Option<String>,
    pub favorite: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Dados do formulário de cadastro e edição.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeviceInput {
    pub group_id: Option<String>,
    /// Credencial salva; quando presente, usuário e autenticação vêm dela.
    pub credential_id: Option<String>,
    pub name: String,
    pub host: String,
    pub port: u32,
    pub protocol: Protocol,
    pub username: String,
    pub auth_method: AuthMethod,
    pub private_key_path: Option<String>,
    /// `None` mantém a senha que já está no cofre.
    pub password: Option<Secret>,
    #[serde(default)]
    pub clear_password: bool,
    pub description: String,
    pub vendor: String,
    pub model: String,
    pub tags: Vec<String>,
    pub color: Option<String>,
    pub connect_timeout_secs: u32,
    pub keepalive_secs: u32,
    pub host_key_policy: HostKeyPolicy,
    pub terminal_type: String,
    pub charset: String,
    #[serde(default)]
    pub legacy_ssh: bool,
    #[serde(default)]
    pub jump_device_id: Option<String>,
}

impl DeviceInput {
    /// Valida e normaliza. O que volta daqui pode ir ao banco.
    pub fn validated(mut self) -> Result<Self> {
        self.name = validate::required_line("name", pick("Nome", "Name"), &self.name, 100)?;
        self.host = validate::host(&self.host)?;
        validate::port(self.port)?;
        self.username =
            validate::line("username", pick("Usuário", "Username"), &self.username, 128)?;
        self.vendor = validate::line("vendor", pick("Fabricante", "Vendor"), &self.vendor, 64)?;
        self.model = validate::line("model", pick("Modelo", "Model"), &self.model, 64)?;
        self.password = validate::secret(self.password)?;
        validate::range(
            "connectTimeoutSecs",
            pick("Timeout (s)", "Timeout (s)"),
            self.connect_timeout_secs,
            1,
            600,
        )?;
        validate::range(
            "keepaliveSecs",
            "Keepalive (s)",
            self.keepalive_secs,
            0,
            3600,
        )?;

        self.description = self.description.trim().to_owned();
        if self.description.chars().count() > 2000
            || self
                .description
                .chars()
                .any(|c| c.is_control() && !"\n\r\t".contains(c))
        {
            return Err(CoreError::validation(
                "description",
                pick(
                    "Descrição: até 2000 caracteres, sem caracteres de controle",
                    "Description: up to 2000 characters, no control characters",
                ),
            ));
        }

        self.group_id = self.group_id.filter(|v| !v.is_empty());
        self.credential_id = self.credential_id.filter(|v| !v.is_empty());
        self.jump_device_id = self.jump_device_id.filter(|v| !v.is_empty());

        if self.credential_id.is_some() {
            // Tudo o que é acesso passa a vir da credencial salva.
            self.username.clear();
            self.private_key_path = None;
            self.password = None;
        } else {
            if self.protocol == Protocol::Telnet && self.auth_method == AuthMethod::PrivateKey {
                return Err(CoreError::validation(
                    "authMethod",
                    pick(
                        "Telnet só autentica por senha",
                        "Telnet only authenticates by password",
                    ),
                ));
            }
            self.private_key_path =
                private_key_path(self.auth_method, self.private_key_path.as_deref())?;
        }

        self.legacy_ssh &= self.protocol == Protocol::Ssh;
        self.tags = normalize_tags(&self.tags)?;
        self.color = match self.color.as_deref().map(str::trim) {
            None | Some("") => None,
            Some(c) if is_hex_color(c) => Some(c.to_ascii_lowercase()),
            Some(_) => {
                return Err(CoreError::validation(
                    "color",
                    pick("Cor inválida (use #rrggbb)", "Invalid color (use #rrggbb)"),
                ));
            }
        };
        if !TERMINAL_TYPES.contains(&self.terminal_type.as_str()) {
            return Err(CoreError::validation(
                "terminalType",
                pick("Tipo de terminal desconhecido", "Unknown terminal type"),
            ));
        }
        if !CHARSETS.contains(&self.charset.as_str()) {
            return Err(CoreError::validation(
                "charset",
                pick("Charset não suportado", "Unsupported charset"),
            ));
        }
        Ok(self)
    }
}

/// Caminho obrigatório para chave privada; descartado para senha.
pub(crate) fn private_key_path(method: AuthMethod, path: Option<&str>) -> Result<Option<String>> {
    match method {
        AuthMethod::Password => Ok(None),
        AuthMethod::PrivateKey => {
            let path = validate::required_line(
                "privateKeyPath",
                pick("Arquivo da chave privada", "Private key file"),
                path.unwrap_or_default(),
                1024,
            )?;
            Ok(Some(path))
        }
    }
}

fn normalize_tags(tags: &[String]) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for tag in tags {
        let tag = validate::line("tags", pick("Tag", "Tag"), tag, 32)?;
        let known = out.iter().any(|t| t.to_lowercase() == tag.to_lowercase());
        if !tag.is_empty() && !known {
            out.push(tag);
        }
    }
    if out.len() > 20 {
        return Err(CoreError::validation(
            "tags",
            pick("No máximo 20 tags", "At most 20 tags"),
        ));
    }
    Ok(out)
}

fn is_hex_color(value: &str) -> bool {
    value
        .strip_prefix('#')
        .is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> DeviceInput {
        DeviceInput {
            group_id: None,
            credential_id: None,
            name: "OLT Centro".into(),
            host: "192.0.2.10".into(),
            port: 22,
            protocol: Protocol::Ssh,
            username: "admin".into(),
            auth_method: AuthMethod::Password,
            private_key_path: None,
            password: None,
            clear_password: false,
            description: String::new(),
            vendor: String::new(),
            model: String::new(),
            tags: vec![" Borda ".into(), "borda".into(), String::new()],
            color: Some("#AABBCC".into()),
            connect_timeout_secs: 15,
            keepalive_secs: 30,
            host_key_policy: HostKeyPolicy::Ask,
            terminal_type: "xterm-256color".into(),
            charset: "utf-8".into(),
            legacy_ssh: false,
            jump_device_id: None,
        }
    }

    fn field_of(result: Result<DeviceInput>) -> &'static str {
        match result {
            Err(CoreError::Validation { field, .. }) => field,
            other => panic!("esperava erro de validação, veio {other:?}"),
        }
    }

    #[test]
    fn normalizes_tags_and_color() {
        let ok = input().validated().unwrap();
        assert_eq!(ok.tags, ["Borda"]);
        assert_eq!(ok.color.as_deref(), Some("#aabbcc"));
    }

    #[test]
    fn telnet_refuses_private_key() {
        let mut bad = input();
        bad.protocol = Protocol::Telnet;
        bad.auth_method = AuthMethod::PrivateKey;
        bad.private_key_path = Some("C:/chaves/id".into());
        assert_eq!(field_of(bad.validated()), "authMethod");
    }

    #[test]
    fn private_key_needs_a_path() {
        let mut bad = input();
        bad.auth_method = AuthMethod::PrivateKey;
        assert_eq!(field_of(bad.validated()), "privateKeyPath");
    }

    #[test]
    fn saved_credential_drops_own_access_data() {
        let mut with_credential = input();
        with_credential.credential_id = Some("abc".into());
        with_credential.password = Some(Secret::new("x"));
        let ok = with_credential.validated().unwrap();
        assert!(ok.username.is_empty() && ok.password.is_none());
    }

    #[test]
    fn unknown_fields_are_refused() {
        let json = r#"{"name":"a","hostKeyPolicy":"accept","surprise":1}"#;
        assert!(serde_json::from_str::<DeviceInput>(json).is_err());
    }
}
