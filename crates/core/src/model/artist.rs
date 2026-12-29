use serde::{Deserialize, Serialize};

use super::{EntityId, Mbid};

/// A person or group credited with music.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Artist {
    pub id: EntityId,
    pub mbid: Option<Mbid>,
    pub name: String,
    pub sort_name: Option<String>,
    pub disambiguation: Option<String>,
    #[serde(default)]
    pub deleted: bool,
}

impl Artist {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: EntityId::new(),
            mbid: None,
            name: name.into(),
            sort_name: None,
            disambiguation: None,
            deleted: false,
        }
    }
}

/// Alternative artist name. A separate entity so aliases added concurrently on
/// different devices merge instead of overwriting each other.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtistAlias {
    pub id: EntityId,
    pub artist_id: EntityId,
    pub name: String,
    #[serde(default)]
    pub deleted: bool,
}

impl ArtistAlias {
    pub fn new(artist_id: EntityId, name: impl Into<String>) -> Self {
        Self {
            id: EntityId::new(),
            artist_id,
            name: name.into(),
            deleted: false,
        }
    }
}
