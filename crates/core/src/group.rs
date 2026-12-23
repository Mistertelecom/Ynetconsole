use serde::Serialize;

use crate::{Result, pick, validate};

/// Profundidade máxima da árvore de grupos.
pub const MAX_GROUP_DEPTH: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub id: String,
    pub parent_id: Option<String>,
    pub name: String,
}

pub fn validate_group_name(name: &str) -> Result<String> {
    validate::required_line("name", pick("Nome do grupo", "Group name"), name, 64)
}
