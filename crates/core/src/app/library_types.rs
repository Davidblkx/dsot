//! What user interfaces send and get about the library.

use serde::{Deserialize, Serialize};

use crate::model::{
    Artist, ArtistAlias, EntityId, ExternalId, Mbid, Recording, Release, ReleaseGroup,
    ReleaseGroupType, Track,
};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ArtistInput {
    pub name: String,
    pub sort_name: Option<String>,
    pub disambiguation: Option<String>,
    pub mbid: Option<Mbid>,
}

/// Fields left out stay as they are; empty text clears an optional field.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ArtistPatch {
    pub name: Option<String>,
    pub sort_name: Option<String>,
    pub disambiguation: Option<String>,
    pub mbid: Option<Mbid>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReleaseGroupInput {
    pub artist_id: EntityId,
    pub title: String,
    #[serde(default)]
    pub primary_type: ReleaseGroupType,
    #[serde(default)]
    pub mbid: Option<Mbid>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReleaseInput {
    pub release_group_id: EntityId,
    pub title: String,
    #[serde(default)]
    pub release_date: Option<String>,
    #[serde(default)]
    pub format: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub barcode: Option<String>,
    #[serde(default)]
    pub mbid: Option<Mbid>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RecordingInput {
    pub title: String,
    pub artist_id: Option<EntityId>,
    pub duration_ms: Option<u64>,
    pub isrc: Option<String>,
    pub mbid: Option<Mbid>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackInput {
    pub release_id: EntityId,
    pub recording_id: EntityId,
    pub position: u32,
    /// The first disc by default.
    #[serde(default)]
    pub disc_number: Option<u32>,
    /// The title of the recording by default.
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub mbid: Option<Mbid>,
}

/// Which releases to list; all of them by default.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ReleaseFilter {
    pub release_group: Option<EntityId>,
    pub artist: Option<EntityId>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ArtistDetails {
    #[serde(flatten)]
    pub artist: Artist,
    pub aliases: Vec<ArtistAlias>,
    pub release_groups: Vec<ReleaseGroup>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReleaseGroupDetails {
    #[serde(flatten)]
    pub release_group: ReleaseGroup,
    /// `None` if it was deleted.
    pub artist: Option<Artist>,
    pub releases: Vec<Release>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReleaseDetails {
    #[serde(flatten)]
    pub release: Release,
    pub release_group: Option<ReleaseGroup>,
    pub artist: Option<Artist>,
    pub external_ids: Vec<ExternalId>,
    pub tracks: Vec<TrackDetails>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TrackDetails {
    #[serde(flatten)]
    pub track: Track,
    pub duration_ms: Option<u64>,
    /// Name of the artist if it is not the one of the release.
    pub artist: Option<String>,
    /// The best file of it, if there is any.
    pub playable_asset_id: Option<EntityId>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RecordingDetails {
    #[serde(flatten)]
    pub recording: Recording,
    pub artist: Option<Artist>,
    /// Where it can be found.
    pub releases: Vec<Release>,
    /// The best file of it, if there is any.
    pub playable_asset_id: Option<EntityId>,
}
