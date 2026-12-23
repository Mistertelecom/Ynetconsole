use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PromptInfo {
    pub label: String,
    pub echo: bool,
}

/// Mudanças de estado que a interface acompanha. Os bytes do terminal vão
/// por [`Sink::data`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SessionEvent {
    Connecting,
    Connected,
    HostKey {
        question: u32,
        host: String,
        port: u16,
        algorithm: String,
        fingerprint: String,
    },
    Input {
        question: u32,
        title: String,
        instructions: String,
        prompts: Vec<PromptInfo>,
    },
    Reconnecting {
        attempt: u32,
        delay_secs: u64,
        reason: String,
    },
    /// Último evento da sessão.
    Closed {
        message: String,
        failed: bool,
    },
}

/// Para onde a sessão manda o que produz. No app é um par de canais do Tauri.
pub trait Sink: Send + Sync + 'static {
    /// Bytes em UTF-8; cada entrega precisa ser confirmada com `Sessions::ack`.
    fn data(&self, bytes: Vec<u8>);
    fn event(&self, event: SessionEvent);
}
