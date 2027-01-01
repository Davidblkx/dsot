use serde::{Deserialize, Serialize};

use super::{EntityId, Mbid};

/// Somebody who wrote the music of an album. Not an artist: those play it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Composer {
    pub id: EntityId,
    pub mbid: Option<Mbid>,
    pub name: String,
    pub sort_name: Option<String>,
    pub disambiguation: Option<String>,
    #[serde(default)]
    pub deleted: bool,
}

impl Composer {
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

/// Links an album to a composer. Devices can create the same link twice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseGroupComposer {
    pub id: EntityId,
    pub release_group_id: EntityId,
    pub composer_id: EntityId,
    #[serde(default)]
    pub deleted: bool,
}

impl ReleaseGroupComposer {
    pub fn new(release_group_id: EntityId, composer_id: EntityId) -> Self {
        Self {
            id: EntityId::new(),
            release_group_id,
            composer_id,
            deleted: false,
        }
    }
}

/// Links an album to an artist who takes part in it, but is not its main one.
/// Devices can create the same link twice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseGroupContributor {
    pub id: EntityId,
    pub release_group_id: EntityId,
    pub artist_id: EntityId,
    #[serde(default)]
    pub deleted: bool,
}

impl ReleaseGroupContributor {
    pub fn new(release_group_id: EntityId, artist_id: EntityId) -> Self {
        Self {
            id: EntityId::new(),
            release_group_id,
            artist_id,
            deleted: false,
        }
    }
}
