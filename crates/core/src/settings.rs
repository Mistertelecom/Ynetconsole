use serde::{Deserialize, Serialize};

use crate::{Language, Result, pick, validate};

/// Preferências do aplicativo e valores que preenchem um dispositivo novo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub default_username: String,
    pub default_connect_timeout_secs: u32,
    pub default_keepalive_secs: u32,
    pub terminal_font_size: u32,
    pub scrollback_lines: u32,
    /// Reconecta sozinho depois de uma queda; nunca depois de falha de acesso.
    pub auto_reconnect: bool,
    /// Pede confirmação antes de colar mais de uma linha no terminal.
    pub confirm_multiline_paste: bool,
    pub copy_on_select: bool,
    /// Colore IPs, interfaces e estados na saída que o equipamento manda sem cor.
    pub highlight_output: bool,
    /// Idioma da interface e das mensagens.
    pub language: Language,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            default_username: String::new(),
            default_connect_timeout_secs: 15,
            default_keepalive_secs: 30,
            terminal_font_size: 14,
            scrollback_lines: 5000,
            auto_reconnect: true,
            confirm_multiline_paste: true,
            copy_on_select: false,
            highlight_output: true,
            language: Language::Auto,
        }
    }
}

impl Settings {
    pub fn validated(mut self) -> Result<Self> {
        self.default_username = validate::line(
            "defaultUsername",
            pick("Usuário padrão", "Default username"),
            &self.default_username,
            128,
        )?;
        validate::range(
            "defaultConnectTimeoutSecs",
            pick("Timeout padrão (s)", "Default timeout (s)"),
            self.default_connect_timeout_secs,
            1,
            600,
        )?;
        validate::range(
            "defaultKeepaliveSecs",
            pick("Keepalive padrão (s)", "Default keepalive (s)"),
            self.default_keepalive_secs,
            0,
            3600,
        )?;
        validate::range(
            "terminalFontSize",
            pick("Tamanho da fonte", "Font size"),
            self.terminal_font_size,
            8,
            32,
        )?;
        validate::range(
            "scrollbackLines",
            pick("Linhas de histórico", "Scrollback lines"),
            self.scrollback_lines,
            100,
            100_000,
        )?;
        Ok(self)
    }
}
