use dsot_core::{app, model, storage};

use crate::app::{DsotApp, parse_id};
use crate::error::Result;
use crate::records::{convert, count};

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    #[uniffi(default = None)]
    pub description: Option<String>,
}

impl From<model::Playlist> for Playlist {
    fn from(playlist: model::Playlist) -> Self {
        Self {
            id: playlist.id.to_string(),
            name: playlist.name,
            description: playlist.description,
        }
    }
}

/// A playlist in a list.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PlaylistSummary {
    pub playlist: Playlist,
    pub track_count: u32,
    pub total_duration_ms: u64,
}

impl From<app::PlaylistSummary> for PlaylistSummary {
    fn from(summary: app::PlaylistSummary) -> Self {
        Self {
            playlist: summary.playlist.into(),
            track_count: count(summary.track_count),
            total_duration_ms: summary.total_duration_ms,
        }
    }
}

/// A recording in a playlist or queue, which can have it several times.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ListItem {
    pub id: String,
    pub recording_id: String,
    pub title: String,
    pub artist: Option<String>,
    pub release_id: Option<String>,
    pub release_title: Option<String>,
    pub duration_ms: Option<u64>,
    /// Whether there is a file of it, on any device.
    pub playable: bool,
}

impl From<storage::ListItemDetails> for ListItem {
    fn from(item: storage::ListItemDetails) -> Self {
        Self {
            id: item.id.to_string(),
            recording_id: item.recording_id.to_string(),
            title: item.title,
            artist: item.artist,
            release_id: item.release_id.map(|id| id.to_string()),
            release_title: item.release_title,
            duration_ms: item.duration_ms,
            playable: item.playable_asset_id.is_some(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PlaylistDetails {
    pub playlist: Playlist,
    pub items: Vec<ListItem>,
}

impl From<app::PlaylistDetails> for PlaylistDetails {
    fn from(details: app::PlaylistDetails) -> Self {
        Self {
            playlist: details.playlist.into(),
            items: convert(details.items),
        }
    }
}

pub(crate) fn parse_ids(ids: &[String]) -> Result<Vec<model::EntityId>> {
    ids.iter().map(|id| parse_id(id)).collect()
}

pub(crate) fn index(index: u32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

#[uniffi::export]
impl DsotApp {
    /// By name.
    pub fn list_playlists(&self) -> Result<Vec<PlaylistSummary>> {
        self.run(self.app.list_playlists()).map(convert)
    }

    pub fn get_playlist(&self, id: String) -> Result<PlaylistDetails> {
        self.run(self.app.playlist(parse_id(&id)?)).map(Into::into)
    }

    #[uniffi::method(default(description = None, recording_ids = []))]
    pub fn create_playlist(
        &self,
        name: String,
        description: Option<String>,
        recording_ids: Vec<String>,
    ) -> Result<PlaylistDetails> {
        let input = app::PlaylistInput {
            name,
            description,
            recording_ids: parse_ids(&recording_ids)?,
        };
        self.run(self.app.create_playlist(input)).map(Into::into)
    }

    /// `None` keeps a value, and an empty text removes the description.
    #[uniffi::method(default(name = None, description = None))]
    pub fn update_playlist(
        &self,
        id: String,
        name: Option<String>,
        description: Option<String>,
    ) -> Result<Playlist> {
        let patch = app::PlaylistPatch { name, description };
        let updated = self.app.update_playlist(parse_id(&id)?, patch);
        self.run(updated).map(Into::into)
    }

    /// The recordings and queues stay.
    pub fn delete_playlist(&self, id: String) -> Result<()> {
        self.run(self.app.delete_playlist(parse_id(&id)?))
    }

    #[uniffi::method(default(name = None))]
    pub fn duplicate_playlist(&self, id: String, name: Option<String>) -> Result<PlaylistDetails> {
        let copy = self.app.duplicate_playlist(parse_id(&id)?, name);
        self.run(copy).map(Into::into)
    }

    pub fn add_to_playlist(
        &self,
        id: String,
        recording_ids: Vec<String>,
    ) -> Result<PlaylistDetails> {
        let recordings = parse_ids(&recording_ids)?;
        let changed = self.app.add_to_playlist(parse_id(&id)?, recordings);
        self.run(changed).map(Into::into)
    }

    /// Append everything on a release.
    pub fn add_release_to_playlist(
        &self,
        id: String,
        release_id: String,
    ) -> Result<PlaylistDetails> {
        let (id, release) = (parse_id(&id)?, parse_id(&release_id)?);
        self.run(self.app.add_release_to_playlist(id, release))
            .map(Into::into)
    }

    pub fn remove_playlist_item(&self, id: String, item_id: String) -> Result<PlaylistDetails> {
        let (id, item) = (parse_id(&id)?, parse_id(&item_id)?);
        self.run(self.app.remove_playlist_item(id, item))
            .map(Into::into)
    }

    pub fn reorder_playlist_item(
        &self,
        id: String,
        item_id: String,
        new_index: u32,
    ) -> Result<PlaylistDetails> {
        let (id, item) = (parse_id(&id)?, parse_id(&item_id)?);
        let moved = self.app.reorder_playlist_item(id, item, index(new_index));
        self.run(moved).map(Into::into)
    }
}
