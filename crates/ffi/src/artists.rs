use dsot_core::app::{CatalogArtistSearchRequest, MergeArtistsRequest};
use dsot_core::{app, catalog};

use crate::app::{DsotApp, parse_id};
use crate::error::Result;
use crate::records::{Artist, Problem, convert, count, parse_mbid};

/// An artist in a list.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ArtistSummary {
    pub id: String,
    pub name: String,
    pub sort_name: Option<String>,
    pub disambiguation: Option<String>,
    #[uniffi(default = 0)]
    pub release_count: u32,
}

impl From<app::ArtistSummary> for ArtistSummary {
    fn from(summary: app::ArtistSummary) -> Self {
        Self {
            id: summary.artist.id.to_string(),
            name: summary.artist.name,
            sort_name: summary.artist.sort_name,
            disambiguation: summary.artist.disambiguation,
            release_count: count(summary.release_count),
        }
    }
}

/// Artists that may be the same, the most likely primary one first.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DuplicateArtistGroup {
    pub key: String,
    pub artists: Vec<ArtistSummary>,
}

impl From<app::DuplicateArtistGroup> for DuplicateArtistGroup {
    fn from(group: app::DuplicateArtistGroup) -> Self {
        Self {
            key: group.key,
            artists: convert(group.artists),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct MergeArtistsReport {
    pub target: Artist,
    pub merged_count: u32,
    pub aliases_added: u32,
    pub release_groups_moved: u32,
    pub recordings_moved: u32,
    pub external_ids_moved: u32,
    pub contributions_moved: u32,
}

/// An artist in an online catalog.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CatalogArtist {
    pub provider: String,
    pub external_id: String,
    pub name: String,
    pub disambiguation: Option<String>,
}

impl From<catalog::CatalogArtistSummary> for CatalogArtist {
    fn from(artist: catalog::CatalogArtistSummary) -> Self {
        Self {
            provider: artist.provider,
            external_id: artist.external_id,
            name: artist.name,
            disambiguation: artist.disambiguation,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CatalogArtistSearchReport {
    pub results: Vec<CatalogArtist>,
    /// Catalogs that did not answer.
    pub problems: Vec<Problem>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CatalogArtistDetails {
    pub provider: String,
    pub external_id: String,
    pub name: String,
    pub sort_name: Option<String>,
    pub disambiguation: Option<String>,
    pub mbid: Option<String>,
    pub aliases: Vec<String>,
}

impl From<catalog::CatalogArtistDetails> for CatalogArtistDetails {
    fn from(artist: catalog::CatalogArtistDetails) -> Self {
        Self {
            provider: artist.provider,
            external_id: artist.external_id,
            name: artist.name,
            sort_name: artist.sort_name,
            disambiguation: artist.disambiguation,
            mbid: artist.mbid.map(|mbid| mbid.to_string()),
            aliases: artist.aliases,
        }
    }
}

/// What to change about an artist. `None` keeps a value, and an empty text
/// removes it.
#[derive(Debug, Clone, Default, PartialEq, Eq, uniffi::Record)]
pub struct EnrichArtistRequest {
    #[uniffi(default = None)]
    pub name: Option<String>,
    #[uniffi(default = None)]
    pub sort_name: Option<String>,
    #[uniffi(default = None)]
    pub disambiguation: Option<String>,
    #[uniffi(default = None)]
    pub mbid: Option<String>,
    #[uniffi(default = [])]
    pub add_aliases: Vec<String>,
    /// Remember where it is from: both, or none.
    #[uniffi(default = None)]
    pub provider: Option<String>,
    #[uniffi(default = None)]
    pub external_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EnrichArtistReport {
    pub artist: Artist,
    pub aliases_added: u32,
    pub external_id_added: bool,
}

#[uniffi::export]
impl DsotApp {
    pub fn duplicate_artist_groups(&self) -> Result<Vec<DuplicateArtistGroup>> {
        self.run(self.app.duplicate_artist_groups()).map(convert)
    }

    /// Turn several artists into one. Files stay as they are.
    pub fn merge_artists(
        &self,
        target_id: String,
        source_ids: Vec<String>,
    ) -> Result<MergeArtistsReport> {
        let sources = source_ids.iter().map(|id| parse_id(id));
        let request = MergeArtistsRequest {
            target_id: parse_id(&target_id)?,
            source_ids: sources.collect::<Result<_>>()?,
        };
        let report = self.run(self.app.merge_artists(request))?;
        Ok(MergeArtistsReport {
            target: report.target.into(),
            merged_count: count(report.merged_count),
            aliases_added: count(report.aliases_added),
            release_groups_moved: count(report.release_groups_moved),
            recordings_moved: count(report.recordings_moved),
            external_ids_moved: count(report.external_ids_moved),
            contributions_moved: count(report.contributions_moved),
        })
    }

    /// Without a provider, all available catalogs are asked.
    #[uniffi::method(default(provider = None, limit = None))]
    pub fn search_catalog_artists(
        &self,
        query: String,
        provider: Option<String>,
        limit: Option<u32>,
    ) -> Result<CatalogArtistSearchReport> {
        let request = CatalogArtistSearchRequest {
            query,
            provider,
            limit,
        };
        let report = self.run(self.app.search_catalog_artists(request))?;
        Ok(CatalogArtistSearchReport {
            results: convert(report.results),
            problems: convert(report.errors),
        })
    }

    pub fn lookup_catalog_artist(
        &self,
        provider: String,
        external_id: String,
    ) -> Result<CatalogArtistDetails> {
        let found = self.app.lookup_catalog_artist(&provider, &external_id);
        self.run(found).map(Into::into)
    }

    pub fn enrich_artist(
        &self,
        id: String,
        request: EnrichArtistRequest,
    ) -> Result<EnrichArtistReport> {
        let source = request.provider.zip(request.external_id);
        let request = app::EnrichArtistRequest {
            name: request.name,
            sort_name: request.sort_name,
            disambiguation: request.disambiguation,
            mbid: request.mbid.as_deref().map(parse_mbid).transpose()?,
            add_aliases: request.add_aliases,
            external_id: source.map(|(provider, external_id)| app::ExternalIdInput {
                provider,
                external_id,
            }),
        };
        let report = self.run(self.app.enrich_artist(parse_id(&id)?, request))?;
        Ok(EnrichArtistReport {
            artist: report.artist.into(),
            aliases_added: count(report.aliases_added),
            external_id_added: report.external_id_added,
        })
    }
}
