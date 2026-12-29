use serde::{Deserialize, Serialize};

use super::EntityId;

/// One of the owner's devices, shared through sync so every device knows which
/// peers belong to the library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairedDevice {
    pub id: EntityId,
    pub endpoint_id: String,
    pub name: String,
    pub last_seen_ms: Option<i64>,
    #[serde(default)]
    pub deleted: bool,
}

impl PairedDevice {
    pub fn new(endpoint_id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: EntityId::new(),
            endpoint_id: endpoint_id.into(),
            name: name.into(),
            last_seen_ms: None,
            deleted: false,
        }
    }
}
