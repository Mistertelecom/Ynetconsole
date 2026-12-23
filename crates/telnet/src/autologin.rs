//! Entrada automática: reconhece o pedido de usuário e de senha no fim do que
//! chegou e entrega a linha certa, uma única vez cada. Não faz E/S.

use ynetconsole_core::Secret;
use zeroize::Zeroizing;

/// Depois disso sem achar os pedidos, desiste.
pub(crate) const MAX_RECEIVED: usize = 16 * 1024;
/// Quanto do fim do texto recebido é guardado para procurar o pedido.
const WINDOW: usize = 512;

const USER_PROMPTS: &[&[u8]] = &[
    b"login:",
    b"username:",
    b"user name:",
    b"user:",
    "usuário:".as_bytes(),
    b"usu\xe1rio:", // Latin-1
    b"usuario:",
];
const PASSWORD_PROMPTS: &[&[u8]] = &[b"password:", b"senha:"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    Username,
    Password,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Ainda não mandou nada.
    Start,
    /// Usuário enviado; falta a senha.
    AwaitPassword,
    /// Terminou ou desistiu.
    Finished,
}

pub(crate) struct AutoLogin {
    username: String,
    password: Secret,
    stage: Stage,
    window: Vec<u8>,
    received: usize,
    pending: Option<Step>,
}

impl AutoLogin {
    pub(crate) fn new(username: &str, password: Secret) -> Self {
        Self {
            username: username.to_owned(),
            password,
            stage: Stage::Start,
            window: Vec::new(),
            received: 0,
            pending: None,
        }
    }

    pub(crate) fn is_active(&self) -> bool {
        self.stage != Stage::Finished
    }

    /// Desiste para sempre (o usuário digitou, o prazo acabou...).
    pub(crate) fn give_up(&mut self) {
        self.stage = Stage::Finished;
        self.pending = None;
        self.window.clear();
    }

    /// Registra texto vindo do equipamento (já sem comandos Telnet).
    pub(crate) fn feed(&mut self, data: &[u8]) {
        if !self.is_active() {
            return;
        }
        self.received += data.len();
        if self.received > MAX_RECEIVED {
            self.give_up();
            return;
        }
        self.window.extend_from_slice(data);
        if self.window.len() > WINDOW {
            let excess = self.window.len() - WINDOW;
            self.window.drain(..excess);
        }
        self.pending = self.detect();
    }

    /// O que o fim do texto recebido está pedindo, se algo.
    pub(crate) fn pending(&self) -> Option<Step> {
        self.pending
    }

    fn detect(&mut self) -> Option<Step> {
        let mut text = strip_ansi(&self.window);
        while text
            .last()
            .is_some_and(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n' | 0))
        {
            text.pop();
        }
        text.make_ascii_lowercase();
        let ends = |prompts: &[&[u8]]| prompts.iter().any(|p| text.ends_with(p));
        match self.stage {
            Stage::Start if ends(USER_PROMPTS) => {
                if self.username.is_empty() {
                    // Não temos usuário: quem digita é a pessoa.
                    self.give_up();
                    None
                } else {
                    Some(Step::Username)
                }
            }
            Stage::Start | Stage::AwaitPassword if ends(PASSWORD_PROMPTS) => Some(Step::Password),
            _ => None,
        }
    }

    /// Consome o pedido pendente e devolve a linha (sem o Enter) a enviar.
    pub(crate) fn take_line(&mut self) -> Option<Zeroizing<Vec<u8>>> {
        let step = self.pending.take()?;
        self.window.clear();
        match step {
            Step::Username => {
                self.stage = Stage::AwaitPassword;
                Some(Zeroizing::new(self.username.as_bytes().to_vec()))
            }
            Step::Password => {
                self.stage = Stage::Finished;
                Some(Zeroizing::new(self.password.expose().as_bytes().to_vec()))
            }
        }
    }
}

impl std::fmt::Debug for AutoLogin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AutoLogin")
            .field("stage", &self.stage)
            .finish_non_exhaustive()
    }
}

/// Remove sequências de escape ANSI (CSI, OSC e as curtas). Uma sequência
/// cortada no fim é descartada.
fn strip_ansi(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        let b = input[i];
        i += 1;
        if b != 0x1b {
            out.push(b);
            continue;
        }
        match input.get(i) {
            Some(b'[') => {
                i += 1;
                while i < input.len() && !(0x40..=0x7e).contains(&input[i]) {
                    i += 1;
                }
                i += 1;
            }
            Some(b']') => {
                i += 1;
                while i < input.len() {
                    if input[i] == 0x07 {
                        i += 1;
                        break;
                    }
                    if input[i] == 0x1b && input.get(i + 1) == Some(&b'\\') {
                        i += 2;
                        break;
                    }
                    i += 1;
                }
            }
            Some(c) if (0x20..=0x2f).contains(c) => {
                // ESC ( B e parentes: intermediários e um byte final.
                while i < input.len() && (0x20..=0x2f).contains(&input[i]) {
                    i += 1;
                }
                i += 1;
            }
            Some(_) => i += 1,
            None => {}
        }
    }
    out
}

#[cfg(test)]
mod tests;
