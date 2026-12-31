use dsot_core::app::{ArtistInput, ArtistPatch, ReleaseFilter};
use dsot_core::model;

use crate::app::{DsotApp, parse_id};
use crate::artists::ArtistSummary;
use crate::error::Result;
use crate::records::{
    Artist, ArtistDetails, RecordingDetails, Release, ReleaseDetails, ReleaseGroup, SearchResults,
    Track, convert,
};

#[uniffi::export]
impl DsotApp {
    pub fn search(&self, query: String) -> Result<SearchResults> {
        self.run(self.app.search(query)).map(Into::into)
    }

    pub fn list_artists(&self) -> Result<Vec<ArtistSummary>> {
        self.run(self.app.list_artist_summaries()).map(convert)
    }

    pub fn get_artist(&self, id: String) -> Result<ArtistDetails> {
        self.run(self.app.artist(parse_id(&id)?)).map(Into::into)
    }

    #[uniffi::method(default(sort_name = None, disambiguation = None))]
    pub fn create_artist(
        &self,
        name: String,
        sort_name: Option<String>,
        disambiguation: Option<String>,
    ) -> Result<Artist> {
        let input = ArtistInput {
            name,
            sort_name,
            disambiguation,
            ..ArtistInput::default()
        };
        self.run(self.app.create_artist(input)).map(Into::into)
    }

    /// `None` keeps a value, and an empty text removes it.
    #[uniffi::method(default(name = None, sort_name = None, disambiguation = None))]
    pub fn update_artist(
        &self,
        id: String,
        name: Option<String>,
        sort_name: Option<String>,
        disambiguation: Option<String>,
    ) -> Result<Artist> {
        let patch = ArtistPatch {
            name,
            sort_name,
            disambiguation,
            ..ArtistPatch::default()
        };
        let updated = self.app.update_artist(parse_id(&id)?, patch);
        self.run(updated).map(Into::into)
    }

    pub fn delete_artist(&self, id: String) -> Result<()> {
        self.run(self.app.delete::<model::Artist>(parse_id(&id)?))
    }

    pub fn add_artist_alias(&self, id: String, name: String) -> Result<()> {
        let added = self.app.add_artist_alias(parse_id(&id)?, name);
        self.run(added).map(drop)
    }

    #[uniffi::method(default(artist_id = None))]
    pub fn list_release_groups(&self, artist_id: Option<String>) -> Result<Vec<ReleaseGroup>> {
        let artist = artist_id.as_deref().map(parse_id).transpose()?;
        self.run(self.app.release_groups(artist)).map(convert)
    }

    #[uniffi::method(default(artist_id = None, release_group_id = None))]
    pub fn list_releases(
        &self,
        artist_id: Option<String>,
        release_group_id: Option<String>,
    ) -> Result<Vec<Release>> {
        let filter = ReleaseFilter {
            artist: artist_id.as_deref().map(parse_id).transpose()?,
            release_group: release_group_id.as_deref().map(parse_id).transpose()?,
        };
        self.run(self.app.releases(filter)).map(convert)
    }

    pub fn get_release(&self, id: String) -> Result<ReleaseDetails> {
        self.run(self.app.release(parse_id(&id)?)).map(Into::into)
    }

    pub fn delete_release(&self, id: String) -> Result<()> {
        self.run(self.app.delete::<model::Release>(parse_id(&id)?))
    }

    pub fn get_recording(&self, id: String) -> Result<RecordingDetails> {
        self.run(self.app.recording(parse_id(&id)?)).map(Into::into)
    }

    #[uniffi::method(default(release_id = None))]
    pub fn list_tracks(&self, release_id: Option<String>) -> Result<Vec<Track>> {
        let release = release_id.as_deref().map(parse_id).transpose()?;
        self.run(self.app.tracks(release)).map(convert)
    }
}
