use dsot_core::{app, model};

use crate::app::{DsotApp, parse_id};
use crate::composers::Composer;
use crate::error::Result;
use crate::records::{Artist, Release, ReleaseGroup, convert, count};

/// An album in a list.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AlbumSummary {
    pub id: String,
    pub title: String,
    pub artist_id: String,
    /// Empty if the artist was deleted.
    pub artist_name: String,
    /// Like `album`.
    pub primary_type: String,
    pub release_count: u32,
    /// The release to open: the default one, or else the only one.
    pub effective_release_id: Option<String>,
    /// The original year, or else that of the earliest release.
    pub effective_year: Option<i32>,
    #[uniffi(default = [])]
    pub composers: Vec<Composer>,
}

impl From<app::AlbumSummary> for AlbumSummary {
    fn from(album: app::AlbumSummary) -> Self {
        let group = album.release_group;
        Self {
            id: group.id.to_string(),
            title: group.title,
            artist_id: group.artist_id.to_string(),
            artist_name: album.artist_name,
            primary_type: group.primary_type.into(),
            release_count: count(album.release_count),
            effective_release_id: album.effective_release_id.map(|id| id.to_string()),
            effective_year: album.effective_year,
            composers: convert(album.composers),
        }
    }
}

/// The albums of an artist by kind, each of them by year.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ArtistDiscography {
    #[uniffi(default = [])]
    pub albums: Vec<AlbumSummary>,
    #[uniffi(default = [])]
    pub live_albums: Vec<AlbumSummary>,
    #[uniffi(default = [])]
    pub eps_and_singles: Vec<AlbumSummary>,
    #[uniffi(default = [])]
    pub compilations_and_soundtracks: Vec<AlbumSummary>,
    /// Albums of others.
    #[uniffi(default = [])]
    pub appears_on: Vec<AlbumSummary>,
}

impl From<app::ArtistDiscography> for ArtistDiscography {
    fn from(found: app::ArtistDiscography) -> Self {
        Self {
            albums: convert(found.albums),
            live_albums: convert(found.live_albums),
            eps_and_singles: convert(found.eps_and_singles),
            compilations_and_soundtracks: convert(found.compilations_and_soundtracks),
            appears_on: convert(found.appears_on),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ReleaseGroupDetails {
    pub release_group: ReleaseGroup,
    /// `None` if it was deleted.
    pub artist: Option<Artist>,
    /// Oldest first.
    pub releases: Vec<Release>,
    pub effective_release_id: Option<String>,
    pub effective_year: Option<i32>,
    pub composers: Vec<Composer>,
    pub contributors: Vec<Artist>,
}

impl From<app::ReleaseGroupDetails> for ReleaseGroupDetails {
    fn from(details: app::ReleaseGroupDetails) -> Self {
        Self {
            release_group: details.release_group.into(),
            artist: details.artist.map(Into::into),
            releases: convert(details.releases),
            effective_release_id: details.effective_release_id.map(|id| id.to_string()),
            effective_year: details.effective_year,
            composers: convert(details.composers),
            contributors: convert(details.contributors),
        }
    }
}

/// What to change about an album. `None` keeps a value.
#[derive(Debug, Clone, Default, PartialEq, Eq, uniffi::Record)]
pub struct ReleaseGroupPatch {
    #[uniffi(default = None)]
    pub title: Option<String>,
    #[uniffi(default = None)]
    pub primary_type: Option<String>,
    #[uniffi(default = None)]
    pub first_release_year: Option<i32>,
    /// Remove the year, so that the dates of the releases count.
    #[uniffi(default = false)]
    pub clear_first_release_year: bool,
    #[uniffi(default = None)]
    pub default_release_id: Option<String>,
    #[uniffi(default = false)]
    pub clear_default_release: bool,
}

/// `None` to keep a value, and `Some(None)` to remove it.
fn change<T>(value: Option<T>, clear: bool) -> Option<Option<T>> {
    if clear { Some(None) } else { value.map(Some) }
}

pub(crate) fn parse_ids(ids: &[String]) -> Result<Vec<model::EntityId>> {
    ids.iter().map(|id| parse_id(id)).collect()
}

#[uniffi::export]
impl DsotApp {
    /// All albums, by title.
    pub fn list_albums(&self) -> Result<Vec<AlbumSummary>> {
        self.run(self.app.list_albums()).map(convert)
    }

    pub fn get_release_group(&self, id: String) -> Result<ReleaseGroupDetails> {
        let details = self.app.release_group(parse_id(&id)?);
        self.run(details).map(Into::into)
    }

    pub fn update_release_group(
        &self,
        id: String,
        patch: ReleaseGroupPatch,
    ) -> Result<ReleaseGroup> {
        let default = patch.default_release_id.as_deref().map(parse_id);
        let patch = app::ReleaseGroupPatch {
            title: patch.title,
            primary_type: patch.primary_type.map(Into::into),
            first_release_year: change(patch.first_release_year, patch.clear_first_release_year),
            default_release_id: change(default.transpose()?, patch.clear_default_release),
        };
        let updated = self.app.update_release_group(parse_id(&id)?, patch);
        self.run(updated).map(Into::into)
    }

    /// Replace the composers of an album. Returns the new ones.
    pub fn set_album_composers(
        &self,
        id: String,
        composer_ids: Vec<String>,
    ) -> Result<Vec<Composer>> {
        let composers = parse_ids(&composer_ids)?;
        let set = self.app.set_album_composers(parse_id(&id)?, composers);
        self.run(set).map(convert)
    }

    /// Returns all contributors of the album.
    pub fn add_album_contributor(&self, id: String, artist_id: String) -> Result<Vec<Artist>> {
        let (id, artist) = (parse_id(&id)?, parse_id(&artist_id)?);
        self.run(self.app.add_album_contributor(id, artist))
            .map(convert)
    }

    /// Returns the contributors that are left.
    pub fn remove_album_contributor(&self, id: String, artist_id: String) -> Result<Vec<Artist>> {
        let (id, artist) = (parse_id(&id)?, parse_id(&artist_id)?);
        self.run(self.app.remove_album_contributor(id, artist))
            .map(convert)
    }
}
