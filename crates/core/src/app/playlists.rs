//! Playlists: recordings in an order of their own.

use serde::Deserialize;

use super::{App, optional, required};
use crate::error::Result;
use crate::model::{EntityId, Playlist};
use crate::storage::{PlaylistDetails, PlaylistSummary};

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PlaylistInput {
    pub name: String,
    pub description: Option<String>,
    /// What to put in right away.
    pub recording_ids: Vec<EntityId>,
}

/// Fields left out stay as they are; empty text clears the description.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PlaylistPatch {
    pub name: Option<String>,
    pub description: Option<String>,
}

impl App {
    /// Every playlist, by name.
    pub async fn list_playlists(&self) -> Result<Vec<PlaylistSummary>> {
        self.library(|library| library.list_playlist_summaries())
            .await
    }

    pub async fn playlist(&self, id: EntityId) -> Result<PlaylistDetails> {
        self.library(move |library| library.playlist_details(id))
            .await
    }

    pub async fn create_playlist(&self, input: PlaylistInput) -> Result<PlaylistDetails> {
        let name = required("the name", &input.name)?;
        self.library(move |library| {
            let playlist = Playlist {
                description: optional(input.description),
                ..Playlist::new(name, library.now_ms())
            };
            library.create_playlist(&playlist, &input.recording_ids)
        })
        .await
    }

    pub async fn update_playlist(&self, id: EntityId, patch: PlaylistPatch) -> Result<Playlist> {
        let name = patch.name.map(|name| required("the name", &name));
        let name = name.transpose()?;
        self.library(move |library| {
            let old: Playlist = library.require(id)?;
            let mut playlist = old.clone();
            playlist.name = name.unwrap_or(playlist.name);
            if patch.description.is_some() {
                playlist.description = optional(patch.description);
            }
            if playlist != old {
                playlist.updated_at_ms = library.now_ms();
                library.put(&playlist)?;
            }
            Ok(playlist)
        })
        .await
    }

    pub async fn delete_playlist(&self, id: EntityId) -> Result<()> {
        self.delete::<Playlist>(id).await
    }

    /// By default, the copy is called "… (copy)".
    pub async fn duplicate_playlist(
        &self,
        id: EntityId,
        name: Option<String>,
    ) -> Result<PlaylistDetails> {
        self.library(move |library| {
            let old: Playlist = library.require(id)?;
            let name = optional(name).unwrap_or_else(|| format!("{} (copy)", old.name));
            let recordings = library.recordings_in_playlist(id)?;
            let playlist = Playlist {
                description: old.description,
                ..Playlist::new(name, library.now_ms())
            };
            library.create_playlist(&playlist, &recordings)
        })
        .await
    }

    pub async fn add_to_playlist(
        &self,
        id: EntityId,
        recordings: Vec<EntityId>,
    ) -> Result<PlaylistDetails> {
        self.library(move |library| library.add_to_playlist(id, &recordings))
            .await
    }

    /// Append everything on a release.
    pub async fn add_release_to_playlist(
        &self,
        id: EntityId,
        release: EntityId,
    ) -> Result<PlaylistDetails> {
        self.library(move |library| {
            let recordings = library.recordings_on_release(release)?;
            library.add_to_playlist(id, &recordings)
        })
        .await
    }

    pub async fn remove_playlist_item(
        &self,
        id: EntityId,
        item: EntityId,
    ) -> Result<PlaylistDetails> {
        self.library(move |library| library.remove_playlist_item(id, item))
            .await
    }

    pub async fn reorder_playlist_item(
        &self,
        id: EntityId,
        item: EntityId,
        new_index: usize,
    ) -> Result<PlaylistDetails> {
        self.library(move |library| library.reorder_playlist_item(id, item, new_index))
            .await
    }
}
