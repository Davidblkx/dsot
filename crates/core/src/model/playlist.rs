use serde::{Deserialize, Serialize};

use super::EntityId;

/// A list of recordings in an order of its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Playlist {
    pub id: EntityId,
    pub name: String,
    pub description: Option<String>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    #[serde(default)]
    pub deleted: bool,
}

impl Playlist {
    pub fn new(name: impl Into<String>, now_ms: i64) -> Self {
        Self {
            id: EntityId::new(),
            name: name.into(),
            description: None,
            created_at_ms: now_ms,
            updated_at_ms: now_ms,
            deleted: false,
        }
    }
}

/// The same recording can be in a playlist several times.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaylistItem {
    pub id: EntityId,
    pub playlist_id: EntityId,
    pub recording_id: EntityId,
    /// Items are sorted by this, see [`positions_between`](super::positions_between).
    pub position: f64,
    pub added_at_ms: i64,
    #[serde(default)]
    pub deleted: bool,
}

impl PlaylistItem {
    pub fn new(playlist_id: EntityId, recording_id: EntityId, position: f64, now_ms: i64) -> Self {
        Self {
            id: EntityId::new(),
            playlist_id,
            recording_id,
            position,
            added_at_ms: now_ms,
            deleted: false,
        }
    }
}
