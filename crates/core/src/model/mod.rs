//! Core domain model for DSOT.
//!
//! Entities use internal UUIDv7 identifiers (`EntityId`) as primary keys and
//! store optional external catalog anchors (`Mbid`) separately so unmatched
//! files, bootlegs, personal physical copies, and catalog redirects never break
//! internal references.

#[macro_use]
mod lossless_enum;

mod artist;
mod audio_asset;
mod composer;
mod device;
mod external_id;
mod file_location;
mod inbox;
mod library_setting;
mod local_file;
mod playlist;
mod position;
mod queue;
mod recording;
mod release;
mod release_group;
mod track;

pub use artist::{Artist, ArtistAlias};
pub(crate) use audio_asset::RAW_AAC;
pub use audio_asset::{AudioAsset, AudioCodec};
pub use composer::{Composer, ReleaseGroupComposer, ReleaseGroupContributor};
pub use device::PairedDevice;
pub use external_id::{EntityKind, ExternalId};
pub use file_location::{BackendKind, FileLocation};
pub use inbox::{InboxItem, InboxKind, InboxStatus};
pub use library_setting::{LibrarySetting, SyncedSettings};
pub use local_file::{FilePin, LocalFile, LocalFileSource};
pub use playlist::{Playlist, PlaylistItem};
pub use position::{position_between, positions_between, spaced_positions};
pub use queue::{LoopMode, Queue, QueueItem};
pub use recording::Recording;
pub use release::Release;
pub use release_group::{ReleaseGroup, ReleaseGroupType};
pub use track::Track;

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{DsotError, Result};

/// Internal primary identifier for DSOT domain entities (time-ordered UUIDv7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EntityId(Uuid);

impl EntityId {
    /// Generate a new time-ordered UUIDv7 identifier.
    pub fn new() -> Self {
        Self(Uuid::now_v7())
    }

    pub const fn from_uuid(uuid: Uuid) -> Self {
        Self(uuid)
    }

    pub const fn as_uuid(&self) -> Uuid {
        self.0
    }
}

impl Default for EntityId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for EntityId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for EntityId {
    type Err = DsotError;

    fn from_str(s: &str) -> Result<Self> {
        let uuid = Uuid::parse_str(s).map_err(|e| DsotError::InvalidId(e.to_string()))?;
        Ok(Self(uuid))
    }
}

/// External MusicBrainz Identifier (MBID).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Mbid(Uuid);

impl Mbid {
    pub const fn from_uuid(uuid: Uuid) -> Self {
        Self(uuid)
    }

    pub const fn as_uuid(&self) -> Uuid {
        self.0
    }
}

impl fmt::Display for Mbid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for Mbid {
    type Err = DsotError;

    fn from_str(s: &str) -> Result<Self> {
        let uuid = Uuid::parse_str(s).map_err(|e| DsotError::InvalidId(e.to_string()))?;
        Ok(Self(uuid))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entity_id_roundtrips_through_string() {
        let id = EntityId::new();
        let parsed: EntityId = id.to_string().parse().unwrap();
        assert_eq!(id, parsed);
    }

    #[test]
    fn mbid_rejects_invalid_uuid() {
        assert!("not-a-uuid".parse::<Mbid>().is_err());
    }
}
