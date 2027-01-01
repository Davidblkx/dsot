//! Online catalogs.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tokio::task::JoinSet;

use super::{App, aborted, optional, required};
use crate::catalog::{
    CatalogProvider, CatalogReleaseSummary, CatalogSearchQuery, ImportedRelease, ProviderChain,
    ProviderStatus, import_release,
};
use crate::error::{DsotError, Result};
use crate::files::BoxFuture;

pub(super) const DEFAULT_LIMIT: u32 = 10;
pub(super) const MAX_LIMIT: u32 = 100;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CatalogSearchRequest {
    /// Title of the release.
    pub q: String,
    pub artist: Option<String>,
    /// Name of a catalog; all available ones if missing.
    pub provider: Option<String>,
    /// Results per catalog.
    pub limit: Option<u32>,
}

/// A search result that can be imported as `<provider>:<external_id>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CatalogHit {
    pub provider: String,
    #[serde(flatten)]
    pub release: CatalogReleaseSummary,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProviderProblem {
    pub provider: String,
    pub message: String,
}

impl ProviderProblem {
    pub(super) fn new(provider: &str, error: &DsotError) -> Self {
        let message = match error {
            // The provider is a field of its own.
            DsotError::Catalog { message, .. } => message.clone(),
            error => error.to_string(),
        };
        Self {
            provider: provider.to_string(),
            message,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CatalogSearchReport {
    /// Grouped by catalog, in the configured order.
    pub results: Vec<CatalogHit>,
    /// Catalogs that did not answer.
    pub problems: Vec<ProviderProblem>,
}

impl App {
    pub fn catalog_providers(&self) -> Vec<ProviderStatus> {
        self.state().catalogs.status()
    }

    /// Fails only if no catalog answered.
    pub async fn catalog_search(
        &self,
        request: CatalogSearchRequest,
    ) -> Result<CatalogSearchReport> {
        let query = CatalogSearchQuery {
            album: required("the title", &request.q)?,
            artist: optional(request.artist),
            limit: request.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT),
        };
        let search = self.ask_catalogs(request.provider, query, |provider, query| {
            provider.search_releases(query)
        });
        let answers = search.await?;
        let results = answers.found.into_iter();
        let results = results.map(|(provider, release)| CatalogHit { provider, release });
        Ok(CatalogSearchReport {
            results: results.collect(),
            problems: answers.problems,
        })
    }

    /// Ask the named catalog, or all that are available at the same time.
    pub(super) async fn ask_catalogs<Q, T>(
        &self,
        provider: Option<String>,
        query: Q,
        search: Search<Q, T>,
    ) -> Result<Answers<T>>
    where
        Q: Send + Sync + 'static,
        T: Send + 'static,
    {
        let mut chain = self.state().catalogs;
        if let Some(name) = optional(provider) {
            chain = chain.only(&name)?;
        }
        ask(chain, query, search).await
    }

    /// Add a release with its tracks, or update it. `release_ref` is like
    /// `deezer:302127`.
    pub async fn catalog_import(&self, release_ref: &str) -> Result<ImportedRelease> {
        let chain = self.state().catalogs;
        let (provider, id) = chain.resolve(None, release_ref)?;
        import_release(&self.0.store, provider, &id).await
    }
}

/// Ask all available catalogs of a chain at the same time.
pub(super) async fn ask<Q, T>(
    chain: ProviderChain,
    query: Q,
    search: Search<Q, T>,
) -> Result<Answers<T>>
where
    Q: Send + Sync + 'static,
    T: Send + 'static,
{
    let names: Vec<_> = chain.providers().map(|p| p.name().to_string()).collect();
    if names.is_empty() {
        let message = "no catalog is available; see the catalog settings";
        return Err(DsotError::InvalidInput(message.to_string()));
    }
    let query = Arc::new(query);
    let mut searches = JoinSet::new();
    for (index, name) in names.iter().cloned().enumerate() {
        let (chain, query) = (chain.clone(), query.clone());
        searches.spawn(async move {
            let found = async { search(chain.get(&name)?, &query).await };
            (index, found.await)
        });
    }
    let mut answers = Vec::new();
    while let Some(answer) = searches.join_next().await {
        answers.push(answer.map_err(aborted)?);
    }
    answers.sort_by_key(|(index, _)| *index);
    combine(&names, answers)
}

/// One kind of search that every catalog offers.
pub(super) type Search<Q, T> =
    for<'a> fn(&'a dyn CatalogProvider, &'a Q) -> BoxFuture<'a, Result<Vec<T>>>;

pub(super) struct Answers<T> {
    /// With the names of the catalogs, in the configured order.
    pub found: Vec<(String, T)>,
    /// Catalogs that did not answer.
    pub problems: Vec<ProviderProblem>,
}

/// Fails only if no catalog answered.
fn combine<T>(names: &[String], answers: Vec<(usize, Result<Vec<T>>)>) -> Result<Answers<T>> {
    let (mut found, mut problems) = (Vec::new(), Vec::new());
    let mut last_error = None;
    for (index, answer) in answers {
        let provider = &names[index];
        match answer {
            Ok(results) => found.extend(results.into_iter().map(|x| (provider.clone(), x))),
            Err(error) => {
                problems.push(ProviderProblem::new(provider, &error));
                last_error = Some(error);
            }
        }
    }
    match last_error {
        Some(error) if problems.len() == names.len() => Err(error),
        _ => Ok(Answers { found, problems }),
    }
}
