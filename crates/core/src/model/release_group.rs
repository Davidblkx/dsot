use serde::{Deserialize, Serialize};

use super::{EntityId, Mbid};

lossless_enum! {
    /// Main type of a release group.
    #[derive(Default)]
    ReleaseGroupType {
        Album = "album",
        Single = "single",
        Ep = "ep",
        Broadcast = "broadcast",
        Live = "live",
        Compilation = "compilation",
        Soundtrack = "soundtrack",
        Other = "other",
        #[default]
        Unknown = "unknown",
    }
}

/// An album, single, EP… as a concept, grouping its concrete releases.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseGroup {
    pub id: EntityId,
    pub mbid: Option<Mbid>,
    pub artist_id: EntityId,
    pub title: String,
    pub primary_type: ReleaseGroupType,
    /// When the music first came out, whatever the dates of the releases here.
    #[serde(default)]
    pub first_release_year: Option<i32>,
    /// The release to open for this album. It may be gone by now.
    #[serde(default)]
    pub default_release_id: Option<EntityId>,
    #[serde(default)]
    pub deleted: bool,
}

impl ReleaseGroup {
    pub fn new(artist_id: EntityId, title: impl Into<String>) -> Self {
        Self {
            id: EntityId::new(),
            mbid: None,
            artist_id,
            title: title.into(),
            primary_type: ReleaseGroupType::default(),
            first_release_year: None,
            default_release_id: None,
            deleted: false,
        }
    }
}
