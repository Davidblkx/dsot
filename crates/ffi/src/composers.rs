use dsot_core::{app, model};

use crate::albums::AlbumSummary;
use crate::app::{DsotApp, parse_id};
use crate::error::Result;
use crate::records::{convert, count};

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Composer {
    pub id: String,
    pub name: String,
    #[uniffi(default = None)]
    pub sort_name: Option<String>,
    #[uniffi(default = None)]
    pub disambiguation: Option<String>,
}

impl From<model::Composer> for Composer {
    fn from(composer: model::Composer) -> Self {
        Self {
            id: composer.id.to_string(),
            name: composer.name,
            sort_name: composer.sort_name,
            disambiguation: composer.disambiguation,
        }
    }
}

/// A composer in a list.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ComposerSummary {
    pub composer: Composer,
    pub album_count: u32,
}

impl From<app::ComposerSummary> for ComposerSummary {
    fn from(summary: app::ComposerSummary) -> Self {
        Self {
            composer: summary.composer.into(),
            album_count: count(summary.album_count),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ComposerDetails {
    pub composer: Composer,
    /// By year.
    pub albums: Vec<AlbumSummary>,
}

impl From<app::ComposerDetails> for ComposerDetails {
    fn from(details: app::ComposerDetails) -> Self {
        Self {
            composer: details.composer.into(),
            albums: convert(details.albums),
        }
    }
}

#[uniffi::export]
impl DsotApp {
    pub fn list_composers(&self) -> Result<Vec<ComposerSummary>> {
        self.run(self.app.list_composers()).map(convert)
    }

    pub fn get_composer(&self, id: String) -> Result<ComposerDetails> {
        self.run(self.app.composer(parse_id(&id)?)).map(Into::into)
    }

    #[uniffi::method(default(sort_name = None, disambiguation = None))]
    pub fn create_composer(
        &self,
        name: String,
        sort_name: Option<String>,
        disambiguation: Option<String>,
    ) -> Result<Composer> {
        let input = app::ComposerInput {
            name,
            sort_name,
            disambiguation,
            mbid: None,
        };
        self.run(self.app.create_composer(input)).map(Into::into)
    }

    /// `None` keeps a value, and an empty text removes it.
    #[uniffi::method(default(name = None, sort_name = None, disambiguation = None))]
    pub fn update_composer(
        &self,
        id: String,
        name: Option<String>,
        sort_name: Option<String>,
        disambiguation: Option<String>,
    ) -> Result<Composer> {
        let patch = app::ComposerPatch {
            name,
            sort_name,
            disambiguation,
            mbid: None,
        };
        let updated = self.app.update_composer(parse_id(&id)?, patch);
        self.run(updated).map(Into::into)
    }

    /// The albums stay, without this composer.
    pub fn delete_composer(&self, id: String) -> Result<()> {
        self.run(self.app.delete_composer(parse_id(&id)?))
    }
}
