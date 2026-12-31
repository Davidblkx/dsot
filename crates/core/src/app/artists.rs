//! Curating artists: finding, merging and completing them.

use serde::{Deserialize, Serialize};

use super::catalog::{DEFAULT_LIMIT, MAX_LIMIT, ProviderProblem};
use super::{App, required};
use crate::catalog::{CatalogArtistDetails, CatalogArtistQuery, CatalogArtistSummary};
use crate::error::Result;
use crate::model::EntityId;
use crate::storage::{
    ArtistSummary, DuplicateArtistGroup, EnrichArtistReport, EnrichArtistRequest,
    MergeArtistsReport, MergeArtistsRequest,
};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CatalogArtistSearchRequest {
    /// Name of the artist.
    #[serde(alias = "q")]
    pub query: String,
    /// Name of a catalog; all available ones if missing.
    pub provider: Option<String>,
    /// Results per catalog.
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CatalogArtistSearchReport {
    /// Grouped by catalog, in the configured order.
    pub results: Vec<CatalogArtistSummary>,
    /// Catalogs that did not answer.
    pub errors: Vec<ProviderProblem>,
}

impl App {
    /// All artists with the number of their releases.
    pub async fn list_artist_summaries(&self) -> Result<Vec<ArtistSummary>> {
        self.library(|library| library.list_artist_summaries())
            .await
    }

    /// Artists that may be the same.
    pub async fn duplicate_artist_groups(&self) -> Result<Vec<DuplicateArtistGroup>> {
        self.library(|library| library.duplicate_artist_groups())
            .await
    }

    /// Turn several artists into one. Files on disk stay as they are.
    pub async fn merge_artists(&self, request: MergeArtistsRequest) -> Result<MergeArtistsReport> {
        self.library(move |library| library.merge_artists(&request))
            .await
    }

    /// Fails only if no catalog answered.
    pub async fn search_catalog_artists(
        &self,
        request: CatalogArtistSearchRequest,
    ) -> Result<CatalogArtistSearchReport> {
        let query = CatalogArtistQuery {
            name: required("the name", &request.query)?,
            limit: request.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT),
        };
        let search = self.ask_catalogs(request.provider, query, |provider, query| {
            provider.search_artists(query)
        });
        let answers = search.await?;
        Ok(CatalogArtistSearchReport {
            results: answers
                .found
                .into_iter()
                .map(|(_, artist)| artist)
                .collect(),
            errors: answers.problems,
        })
    }

    pub async fn lookup_catalog_artist(
        &self,
        provider: &str,
        external_id: &str,
    ) -> Result<CatalogArtistDetails> {
        let external_id = required("the id", external_id)?;
        let chain = self.state().catalogs;
        chain.get(provider)?.lookup_artist(&external_id).await
    }

    /// Store what was chosen from a catalog, or elsewhere.
    pub async fn enrich_artist(
        &self,
        id: EntityId,
        request: EnrichArtistRequest,
    ) -> Result<EnrichArtistReport> {
        self.library(move |library| library.enrich_artist(id, &request))
            .await
    }
}
