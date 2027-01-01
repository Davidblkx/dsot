//! Albums: their year, type, default edition and who takes part in them.

use serde::{Deserialize, Deserializer};

use super::{App, required};
use crate::error::{DsotError, Result};
use crate::model::{Artist, EntityId, Release, ReleaseGroup, ReleaseGroupType};
use crate::storage::AlbumSummary;

/// Fields left out stay as they are. The year and the default release are
/// cleared by `null`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ReleaseGroupPatch {
    pub title: Option<String>,
    pub primary_type: Option<ReleaseGroupType>,
    #[serde(deserialize_with = "given")]
    pub first_release_year: Option<Option<i32>>,
    /// Must be a release of this album.
    #[serde(deserialize_with = "given")]
    pub default_release_id: Option<Option<EntityId>>,
}

/// Tells `null` apart from a missing field.
fn given<'de, T, D>(deserializer: D) -> std::result::Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::deserialize(deserializer).map(Some)
}

impl App {
    /// Every album, by title.
    pub async fn list_albums(&self) -> Result<Vec<AlbumSummary>> {
        self.library(|library| library.list_albums()).await
    }

    pub async fn update_release_group(
        &self,
        id: EntityId,
        patch: ReleaseGroupPatch,
    ) -> Result<ReleaseGroup> {
        let title = patch.title.map(|title| required("the title", &title));
        let title = title.transpose()?;
        if let Some(Some(year)) = patch.first_release_year
            && !(1000..=9999).contains(&year)
        {
            return Err(DsotError::InvalidInput(format!("{year} is not a year")));
        }
        self.library(move |library| {
            let mut group: ReleaseGroup = library.require(id)?;
            group.title = title.unwrap_or(group.title);
            group.primary_type = patch.primary_type.unwrap_or(group.primary_type);
            group.first_release_year = patch.first_release_year.unwrap_or(group.first_release_year);
            if let Some(default) = patch.default_release_id {
                if let Some(release) = default
                    && library.require::<Release>(release)?.release_group_id != id
                {
                    let message = "the default edition must be a release of the album";
                    return Err(DsotError::InvalidInput(message.to_string()));
                }
                group.default_release_id = default;
            }
            library.put(&group)?;
            Ok(group)
        })
        .await
    }

    /// Open this release for the album from now on, or ask which one if `None`.
    pub async fn set_default_release(
        &self,
        album: EntityId,
        release: Option<EntityId>,
    ) -> Result<ReleaseGroup> {
        let patch = ReleaseGroupPatch {
            default_release_id: Some(release),
            ..Default::default()
        };
        self.update_release_group(album, patch).await
    }

    /// Returns all contributors of the album.
    pub async fn add_album_contributor(
        &self,
        album: EntityId,
        artist: EntityId,
    ) -> Result<Vec<Artist>> {
        self.library(move |library| {
            library.add_album_contributor(album, artist)?;
            library.contributors_of(album)
        })
        .await
    }

    /// Returns the contributors that are left.
    pub async fn remove_album_contributor(
        &self,
        album: EntityId,
        artist: EntityId,
    ) -> Result<Vec<Artist>> {
        self.library(move |library| {
            library.remove_album_contributor(album, artist)?;
            library.contributors_of(album)
        })
        .await
    }
}
