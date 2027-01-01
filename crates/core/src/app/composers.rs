//! Composers and the albums they wrote.

use serde::{Deserialize, Serialize};

use super::{App, optional, required};
use crate::error::Result;
use crate::model::{Composer, EntityId, Mbid};
use crate::storage::{AlbumSummary, ComposerSummary};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ComposerInput {
    pub name: String,
    pub sort_name: Option<String>,
    pub disambiguation: Option<String>,
    pub mbid: Option<Mbid>,
}

/// Fields left out stay as they are; empty text clears an optional field.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ComposerPatch {
    pub name: Option<String>,
    pub sort_name: Option<String>,
    pub disambiguation: Option<String>,
    pub mbid: Option<Mbid>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ComposerDetails {
    #[serde(flatten)]
    pub composer: Composer,
    /// By year.
    pub albums: Vec<AlbumSummary>,
}

impl App {
    /// All composers with the number of their albums.
    pub async fn list_composers(&self) -> Result<Vec<ComposerSummary>> {
        self.library(|library| library.list_composer_summaries())
            .await
    }

    pub async fn composer(&self, id: EntityId) -> Result<ComposerDetails> {
        self.library(move |library| {
            Ok(ComposerDetails {
                composer: library.require(id)?,
                albums: library.albums_by_composer(id)?,
            })
        })
        .await
    }

    pub async fn create_composer(&self, input: ComposerInput) -> Result<Composer> {
        let composer = Composer {
            sort_name: optional(input.sort_name),
            disambiguation: optional(input.disambiguation),
            mbid: input.mbid,
            ..Composer::new(required("the name", &input.name)?)
        };
        self.library(move |library| {
            library.put(&composer)?;
            Ok(composer)
        })
        .await
    }

    pub async fn update_composer(&self, id: EntityId, patch: ComposerPatch) -> Result<Composer> {
        let name = patch.name.map(|name| required("the name", &name));
        let name = name.transpose()?;
        self.library(move |library| {
            let mut composer: Composer = library.require(id)?;
            composer.name = name.unwrap_or(composer.name);
            if patch.sort_name.is_some() {
                composer.sort_name = optional(patch.sort_name);
            }
            if patch.disambiguation.is_some() {
                composer.disambiguation = optional(patch.disambiguation);
            }
            composer.mbid = patch.mbid.or(composer.mbid);
            library.put(&composer)?;
            Ok(composer)
        })
        .await
    }

    /// The albums stay, without this composer.
    pub async fn delete_composer(&self, id: EntityId) -> Result<()> {
        self.library(move |library| library.delete_composer(id))
            .await
    }

    /// Replace the composers of an album. Returns the new ones.
    pub async fn set_album_composers(
        &self,
        album: EntityId,
        composers: Vec<EntityId>,
    ) -> Result<Vec<Composer>> {
        self.library(move |library| library.set_album_composers(album, &composers))
            .await
    }
}
