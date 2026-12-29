//! A catalog with a few releases, answering without a network.

use std::sync::{Arc, Mutex};

use dsot_core::catalog::{
    CatalogArtist, CatalogProvider, CatalogRecording, CatalogRelease, CatalogReleaseGroup,
    CatalogReleaseSummary, CatalogSearchQuery, CatalogTrack, ProviderChain,
};
use dsot_core::files::BoxFuture;
use dsot_core::{DsotError, Result};

#[derive(Clone)]
pub struct FakeCatalog {
    pub name: &'static str,
    pub releases: Vec<CatalogRelease>,
    /// Fail every request with this HTTP status.
    pub broken: Option<u16>,
    pub requests: Arc<Mutex<Vec<String>>>,
}

impl Default for FakeCatalog {
    fn default() -> Self {
        Self {
            name: "musicbrainz",
            releases: Vec::new(),
            broken: None,
            requests: Arc::default(),
        }
    }
}

/// The catalogs in this order.
pub fn chain(catalogs: &[&FakeCatalog]) -> ProviderChain {
    let shared = |catalog: &&FakeCatalog| Arc::new((*catalog).clone()) as Arc<dyn CatalogProvider>;
    ProviderChain::new(catalogs.iter().map(shared))
}

impl FakeCatalog {
    pub fn with(releases: impl IntoIterator<Item = CatalogRelease>) -> Self {
        Self {
            releases: releases.into_iter().collect(),
            ..Self::default()
        }
    }

    pub fn requests(&self) -> usize {
        self.requests.lock().unwrap().len()
    }

    fn check(&self, request: String) -> Result<()> {
        self.requests.lock().unwrap().push(request);
        match self.broken {
            Some(status) => Err(DsotError::Network(format!("HTTP {status}"))),
            None => Ok(()),
        }
    }
}

impl CatalogProvider for FakeCatalog {
    fn name(&self) -> &str {
        self.name
    }

    /// Finds everything: telling releases apart is up to the caller.
    fn search_releases<'a>(
        &'a self,
        query: &'a CatalogSearchQuery,
    ) -> BoxFuture<'a, Result<Vec<CatalogReleaseSummary>>> {
        Box::pin(async move {
            self.check(format!("search {}", query.album))?;
            let releases = self.releases.iter().map(|release| CatalogReleaseSummary {
                external_id: release.external_id.clone(),
                title: release.title.clone(),
                track_count: u32::try_from(release.tracks.len()).ok(),
                ..Default::default()
            });
            Ok(releases.collect())
        })
    }

    fn lookup_release<'a>(&'a self, external_id: &'a str) -> BoxFuture<'a, Result<CatalogRelease>> {
        Box::pin(async move {
            self.check(format!("lookup {external_id}"))?;
            let mut releases = self.releases.iter();
            let release = releases.find(|release| release.external_id == external_id);
            let missing = || DsotError::Network(format!("no release {external_id}"));
            release.cloned().ok_or_else(missing)
        })
    }
}

/// A release id, valid as an MBID.
pub fn id(digit: u8) -> String {
    format!("{digit}0000000-0000-4000-8000-000000000000")
}

/// Two albums with the same names and tracks, such as a new recording.
pub fn twins(artist: &str, title: &str, titles: &[&str]) -> FakeCatalog {
    FakeCatalog::with([1, 2].map(|digit| {
        let mut release = release(digit, artist, title, &[titles]);
        release.release_group.mbid = Some(id(digit + 5).parse().unwrap());
        release
    }))
}

/// A release of 2002 with one disc for every list of titles.
pub fn release(digit: u8, artist: &str, title: &str, discs: &[&[&str]]) -> CatalogRelease {
    let external_id = id(digit);
    let tracks = (1..).zip(discs).flat_map(|(disc_number, titles)| {
        (1..)
            .zip(titles.iter())
            .map(move |(position, title)| CatalogTrack {
                mbid: None,
                external_id: None,
                disc_number,
                position,
                title: title.to_string(),
                recording: CatalogRecording {
                    title: title.to_string(),
                    ..Default::default()
                },
            })
    });
    CatalogRelease {
        mbid: Some(external_id.parse().unwrap()),
        external_id,
        title: title.into(),
        artist: CatalogArtist {
            name: artist.into(),
            ..Default::default()
        },
        release_group: CatalogReleaseGroup {
            title: title.into(),
            ..Default::default()
        },
        release_date: Some("2002-09-24".into()),
        tracks: tracks.collect(),
        ..Default::default()
    }
}
