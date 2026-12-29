use serde::{Deserialize, Serialize};

use super::{EntityId, Mbid};

/// Placement of a recording on a release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    pub id: EntityId,
    pub mbid: Option<Mbid>,
    pub release_id: EntityId,
    pub recording_id: EntityId,
    pub disc_number: u32,
    pub position: u32,
    pub title: String,
    #[serde(default)]
    pub deleted: bool,
}

impl Track {
    /// A track on disc 1; set `disc_number` for multi-disc releases.
    pub fn new(
        release_id: EntityId,
        recording_id: EntityId,
        position: u32,
        title: impl Into<String>,
    ) -> Self {
        Self {
            id: EntityId::new(),
            mbid: None,
            release_id,
            recording_id,
            disc_number: 1,
            position,
            title: title.into(),
            deleted: false,
        }
    }
}
