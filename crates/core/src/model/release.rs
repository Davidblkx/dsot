use serde::{Deserialize, Serialize};

use super::{EntityId, Mbid};

/// A concrete edition of a release group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub id: EntityId,
    pub mbid: Option<Mbid>,
    pub release_group_id: EntityId,
    pub title: String,
    pub barcode: Option<String>,
    /// Partial ISO date: `YYYY`, `YYYY-MM` or `YYYY-MM-DD`.
    pub release_date: Option<String>,
    pub format: Option<String>,
    pub label: Option<String>,
    #[serde(default)]
    pub deleted: bool,
}

impl Release {
    pub fn new(release_group_id: EntityId, title: impl Into<String>) -> Self {
        Self {
            id: EntityId::new(),
            mbid: None,
            release_group_id,
            title: title.into(),
            barcode: None,
            release_date: None,
            format: None,
            label: None,
            deleted: false,
        }
    }
}
