use serde::{Deserialize, Serialize};

use super::EntityId;

lossless_enum! {
    /// Kind of entity an external id belongs to.
    EntityKind {
        Artist = "artist",
        ReleaseGroup = "release_group",
        Release = "release",
        Recording = "recording",
        Track = "track",
        Composer = "composer",
        ReleaseGroupComposer = "release_group_composer",
        ReleaseGroupContributor = "release_group_contributor",
        Playlist = "playlist",
        PlaylistItem = "playlist_item",
        Queue = "queue",
        QueueItem = "queue_item",
        LibrarySetting = "library_setting",
    }
}

/// Name of an entity in an online catalog. One entity can have several.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalId {
    pub id: EntityId,
    pub entity_kind: EntityKind,
    pub entity_id: EntityId,
    /// Lowercase name of the catalog, such as `discogs`.
    pub provider: String,
    pub external_id: String,
    #[serde(default)]
    pub deleted: bool,
}

impl ExternalId {
    pub fn new(
        entity_kind: EntityKind,
        entity_id: EntityId,
        provider: impl Into<String>,
        external_id: impl Into<String>,
    ) -> Self {
        Self {
            id: EntityId::new(),
            entity_kind,
            entity_id,
            provider: provider.into(),
            external_id: external_id.into(),
            deleted: false,
        }
    }
}
