use thiserror::Error;

use crate::tr;

/// Erros do domínio. As mensagens são mostradas ao usuário.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum CoreError {
    #[error("{message}")]
    Validation {
        field: &'static str,
        message: String,
    },
    #[error("{}", tr!("{what} não encontrado", "{what} not found", what = noun(.0)))]
    NotFound(&'static str),
    #[error("{0}")]
    Conflict(String),
}

impl CoreError {
    pub fn validation(field: &'static str, message: impl Into<String>) -> Self {
        Self::Validation {
            field,
            message: message.into(),
        }
    }
}

/// O substantivo guardado em `NotFound` é escrito em português; no inglês
/// os conhecidos são traduzidos e qualquer outro sai como veio.
fn noun(name: &'static str) -> &'static str {
    if !crate::english() {
        return name;
    }
    match name {
        "Dispositivo" => "Device",
        "Credencial" => "Credential",
        "Grupo" => "Group",
        "Chave" => "Key",
        other => other,
    }
}

pub type Result<T, E = CoreError> = std::result::Result<T, E>;
