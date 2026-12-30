use dsot_core::app::CatalogSearchRequest;
use dsot_core::{app, catalog};

use crate::app::DsotApp;
use crate::error::Result;
use crate::records::{Artist, Problem, Release, convert, count};

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CatalogProvider {
    pub name: String,
    pub available: bool,
    /// Why it is not available.
    pub reason: Option<String>,
}

impl From<catalog::ProviderStatus> for CatalogProvider {
    fn from(status: catalog::ProviderStatus) -> Self {
        Self {
            name: status.name,
            available: status.available,
            reason: status.reason,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CatalogHit {
    /// Names the release for an import, like `deezer:302127`.
    pub release_ref: String,
    pub provider: String,
    pub title: String,
    pub artist: Option<String>,
    pub release_date: Option<String>,
    pub track_count: Option<u32>,
}

impl From<app::CatalogHit> for CatalogHit {
    fn from(hit: app::CatalogHit) -> Self {
        Self {
            release_ref: format!("{}:{}", hit.provider, hit.release.external_id),
            provider: hit.provider,
            title: hit.release.title,
            artist: hit.release.artist,
            release_date: hit.release.release_date,
            track_count: hit.release.track_count,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CatalogSearchReport {
    pub results: Vec<CatalogHit>,
    /// Catalogs that did not answer.
    pub problems: Vec<Problem>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ImportedRelease {
    pub release: Release,
    pub artist: Artist,
    pub track_count: u32,
}

#[uniffi::export]
impl DsotApp {
    pub fn catalog_providers(&self) -> Vec<CatalogProvider> {
        convert(self.app.catalog_providers())
    }

    /// Without a provider, all available catalogs are asked.
    #[uniffi::method(default(artist = None, provider = None, limit = None))]
    pub fn catalog_search(
        &self,
        query: String,
        artist: Option<String>,
        provider: Option<String>,
        limit: Option<u32>,
    ) -> Result<CatalogSearchReport> {
        let request = CatalogSearchRequest {
            q: query,
            artist,
            provider,
            limit,
        };
        let report = self.run(self.app.catalog_search(request))?;
        let problems = report.problems.into_iter().map(|problem| Problem {
            item: problem.provider,
            reason: problem.message,
        });
        Ok(CatalogSearchReport {
            results: convert(report.results),
            problems: problems.collect(),
        })
    }

    pub fn catalog_import(&self, release_ref: String) -> Result<ImportedRelease> {
        let imported = self.run(self.app.catalog_import(&release_ref))?;
        Ok(ImportedRelease {
            release: imported.release.into(),
            artist: imported.artist.into(),
            track_count: count(imported.track_count),
        })
    }
}
