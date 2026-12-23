//! Tipos do domínio, validação e erros. Sem I/O.

mod credential;
mod device;
mod error;
mod group;
mod secret;
mod settings;
mod validate;

pub use credential::{Credential, CredentialInput};
pub use device::{AuthMethod, Device, DeviceInput, HostKeyPolicy, Protocol};
pub use error::{CoreError, Result};
pub use group::{Group, MAX_GROUP_DEPTH, validate_group_name};
pub use secret::Secret;
pub use settings::Settings;
