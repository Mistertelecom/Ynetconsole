use serde::Serialize;
use ynetconsole_core::{CoreError, pick};
use ynetconsole_manager::ManagerError;
use ynetconsole_session::SessionError;

/// Erro devolvido ao frontend. Detalhes internos ficam só no log.
#[derive(Debug, Serialize)]
pub struct CommandError {
    code: &'static str,
    message: String,
    field: Option<&'static str>,
}

impl CommandError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            field: None,
        }
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new("invalid", message)
    }

    pub fn startup(message: &str) -> Self {
        Self::new("startup", message)
    }
}

impl From<ManagerError> for CommandError {
    fn from(error: ManagerError) -> Self {
        match error {
            ManagerError::Core(CoreError::Validation { field, message }) => Self {
                code: "validation",
                message,
                field: Some(field),
            },
            ManagerError::Core(e @ CoreError::NotFound(_)) => Self::new("not_found", e.to_string()),
            ManagerError::Core(e @ CoreError::Conflict(_)) => Self::new("conflict", e.to_string()),
            ManagerError::Vault(e) => {
                tracing::error!(error = %e, "cofre");
                Self::new("vault", e.to_string())
            }
            ManagerError::Db(e) => {
                tracing::error!(error = %e, "banco de dados");
                Self::new(
                    "database",
                    pick(
                        "Falha no banco de dados. Detalhes no log.",
                        "Database failure. Details in the log.",
                    ),
                )
            }
            ManagerError::Internal(e) => {
                tracing::error!(error = %e, "falha interna");
                Self::new(
                    "internal",
                    pick(
                        "Falha interna. Detalhes no log.",
                        "Internal failure. Details in the log.",
                    ),
                )
            }
        }
    }
}

impl From<SessionError> for CommandError {
    fn from(error: SessionError) -> Self {
        match error {
            SessionError::Manager(e) => e.into(),
            SessionError::Gone => Self::new("gone", error.to_string()),
            SessionError::Limit | SessionError::TooLarge | SessionError::Size => {
                Self::new("invalid", error.to_string())
            }
        }
    }
}

pub type CommandResult<T> = Result<T, CommandError>;
