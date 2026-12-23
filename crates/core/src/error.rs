use thiserror::Error;

/// Erros do domínio. As mensagens são mostradas ao usuário.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum CoreError {
    #[error("{message}")]
    Validation {
        field: &'static str,
        message: String,
    },
    #[error("{0} não encontrado")]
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

pub type Result<T, E = CoreError> = std::result::Result<T, E>;
