use serde::{Deserialize, Serialize};

use super::{EntityId, Mbid};

/// A distinct recorded performance, independent of where it was released.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recording {
    pub id: EntityId,
    pub mbid: Option<Mbid>,
    pub title: String,
    pub duration_ms: Option<u64>,
    pub isrc: Option<String>,
    /// Known without a release; recordings on a release may leave it empty.
    #[serde(default)]
    pub artist_id: Option<EntityId>,
    #[serde(default)]
    pub deleted: bool,
}

impl Recording {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            id: EntityId::new(),
            mbid: None,
            title: title.into(),
            duration_ms: None,
            isrc: None,
            artist_id: None,
            deleted: false,
        }
    }
}
