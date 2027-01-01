//! Release metadata from online catalogs, independent of which one it is.
//!
//! The importer only knows [`CatalogProvider`], so another catalog can be
//! added without changing how files are matched and stored.

mod chain;
mod deezer;
mod discogs;
mod discogs_pos;
mod http;
mod import;
mod musicbrainz;
mod persist;
pub(crate) mod text;

use serde::Serialize;

pub use chain::{ProviderChain, ProviderStatus, parse_release_ref};
pub use deezer::DeezerCatalogProvider;
pub use discogs::DiscogsCatalogProvider;
pub use http::RequestPolicy;
pub(crate) use http::describe;
pub use import::{ImportedRelease, import_release};
pub use musicbrainz::MusicBrainzCatalogProvider;
pub use persist::{PersistedRelease, save_catalog_release};

use crate::error::Result;
use crate::files::BoxFuture;
use crate::model::{Mbid, ReleaseGroupType};

/// Names of the known providers.
pub const DEEZER: &str = "deezer";
pub const DISCOGS: &str = "discogs";
pub const MUSICBRAINZ: &str = "musicbrainz";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CatalogArtist {
    pub mbid: Option<Mbid>,
    /// Its id at the provider, if it has one of its own.
    pub external_id: Option<String>,
    pub name: String,
    pub sort_name: Option<String>,
    pub disambiguation: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CatalogReleaseGroup {
    pub mbid: Option<Mbid>,
    /// Its id at the provider, if it has one of its own.
    pub external_id: Option<String>,
    pub title: String,
    /// `None` if the catalog does not say.
    pub primary_type: Option<ReleaseGroupType>,
    /// When the music first came out. `None` if the catalog only knows the
    /// date of the release.
    pub first_release_year: Option<i32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CatalogRecording {
    pub mbid: Option<Mbid>,
    /// Its id at the provider, if it has one of its own.
    pub external_id: Option<String>,
    pub title: String,
    /// `None` if it is the artist of the release.
    pub artist: Option<CatalogArtist>,
    pub duration_ms: Option<u64>,
    pub isrc: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CatalogTrack {
    pub mbid: Option<Mbid>,
    /// Its id at the provider, if it has one of its own.
    pub external_id: Option<String>,
    pub disc_number: u32,
    pub position: u32,
    pub title: String,
    pub recording: CatalogRecording,
}

/// A release with its complete track list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CatalogRelease {
    /// Identifies the release at its provider.
    pub external_id: String,
    pub mbid: Option<Mbid>,
    pub title: String,
    pub artist: CatalogArtist,
    pub release_group: CatalogReleaseGroup,
    pub release_date: Option<String>,
    pub barcode: Option<String>,
    pub format: Option<String>,
    pub label: Option<String>,
    /// Where it was released, as the catalog writes it.
    pub country: Option<String>,
    pub tracks: Vec<CatalogTrack>,
}

/// A search result.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CatalogReleaseSummary {
    pub external_id: String,
    pub title: String,
    pub artist: Option<String>,
    pub release_date: Option<String>,
    pub track_count: Option<u32>,
    pub country: Option<String>,
    pub format: Option<String>,
    pub label: Option<String>,
}

/// An artist found by its name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CatalogArtistSummary {
    pub provider: String,
    /// Identifies the artist at its provider.
    pub external_id: String,
    pub mbid: Option<Mbid>,
    pub name: String,
    pub sort_name: Option<String>,
    pub disambiguation: Option<String>,
}

/// Everything a catalog says about an artist that the library can store.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CatalogArtistDetails {
    pub provider: String,
    /// Identifies the artist at its provider.
    pub external_id: String,
    pub mbid: Option<Mbid>,
    pub name: String,
    pub sort_name: Option<String>,
    pub disambiguation: Option<String>,
    /// Other names, each of them once.
    pub aliases: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogArtistQuery {
    pub name: String,
    pub limit: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CatalogSearchQuery {
    pub album: String,
    pub artist: Option<String>,
    pub limit: u32,
}

/// An online catalog of releases and artists.
pub trait CatalogProvider: Send + Sync {
    /// Lowercase identifier, stored with the ids of its entities.
    fn name(&self) -> &str;

    /// Releases like the wanted one, best match first.
    fn search_releases<'a>(
        &'a self,
        query: &'a CatalogSearchQuery,
    ) -> BoxFuture<'a, Result<Vec<CatalogReleaseSummary>>>;

    /// All releases of an album, in any order. None if the catalog does not
    /// know albums by their MBID.
    fn list_group_releases<'a>(
        &'a self,
        _release_group: Mbid,
    ) -> BoxFuture<'a, Result<Vec<CatalogReleaseSummary>>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn lookup_release<'a>(&'a self, external_id: &'a str) -> BoxFuture<'a, Result<CatalogRelease>>;

    /// Artists with a name like the wanted one, best match first.
    fn search_artists<'a>(
        &'a self,
        query: &'a CatalogArtistQuery,
    ) -> BoxFuture<'a, Result<Vec<CatalogArtistSummary>>>;

    fn lookup_artist<'a>(
        &'a self,
        external_id: &'a str,
    ) -> BoxFuture<'a, Result<CatalogArtistDetails>>;
}
