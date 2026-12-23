//! Sessões abertas: cada uma é uma tarefa dona da própria conexão.

mod actor;
mod charset;
mod event;
mod registry;

pub use event::{PromptInfo, SessionEvent, Sink};
pub use registry::{Answer, MAX_SESSIONS, SessionError, Sessions};
