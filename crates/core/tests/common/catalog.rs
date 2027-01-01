//! A catalog with a few releases, answering without a network.

use std::sync::{Arc, Mutex};

use dsot_core::catalog::{
    CatalogArtist, CatalogArtistDetails, CatalogArtistQuery, CatalogArtistSummary, CatalogProvider,
    CatalogRecording, CatalogRelease, CatalogReleaseGroup, CatalogReleaseSummary,
    CatalogSearchQuery, CatalogTrack, ProviderChain,
};
use dsot_core::files::BoxFuture;
use dsot_core::model::Mbid;
use dsot_core::{DsotError, Result};

#[derive(Clone)]
pub struct FakeCatalog {
    pub name: &'static str,
    pub releases: Vec<CatalogRelease>,
    pub artists: Vec<CatalogArtistDetails>,
    /// Fail every request with this HTTP status.
    pub broken: Option<u16>,
    /// Time to find releases.
    pub slow: Option<std::time::Duration>,
    pub requests: Arc<Mutex<Vec<String>>>,
}

impl Default for FakeCatalog {
    fn default() -> Self {
        Self {
            name: "musicbrainz",
            releases: Vec::new(),
            artists: Vec::new(),
            broken: None,
            slow: None,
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
            if let Some(time) = self.slow {
                tokio::time::sleep(time).await;
            }
            self.check(format!("search {}", query.album))?;
            let releases = self.releases.iter().map(|release| CatalogReleaseSummary {
                external_id: release.external_id.clone(),
                title: release.title.clone(),
                track_count: u32::try_from(release.tracks.len()).ok(),
                release_date: release.release_date.clone(),
                country: release.country.clone(),
                ..Default::default()
            });
            Ok(releases.collect())
        })
    }

    fn list_group_releases<'a>(
        &'a self,
        release_group: Mbid,
    ) -> BoxFuture<'a, Result<Vec<CatalogReleaseSummary>>> {
        Box::pin(async move {
            self.check(format!("album {release_group}"))?;
            let releases = self.releases.iter();
            let releases = releases.filter(|x| x.release_group.mbid == Some(release_group));
            let releases = releases.map(|release| CatalogReleaseSummary {
                external_id: release.external_id.clone(),
                title: release.title.clone(),
                release_date: release.release_date.clone(),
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

    /// Finds everyone, like `search_releases`.
    fn search_artists<'a>(
        &'a self,
        query: &'a CatalogArtistQuery,
    ) -> BoxFuture<'a, Result<Vec<CatalogArtistSummary>>> {
        Box::pin(async move {
            self.check(format!("search artist {}", query.name))?;
            let artists = self.artists.iter().cloned();
            let artists = artists.map(|artist| CatalogArtistSummary {
                provider: artist.provider,
                external_id: artist.external_id,
                mbid: artist.mbid,
                name: artist.name,
                sort_name: artist.sort_name,
                disambiguation: artist.disambiguation,
            });
            Ok(artists.take(query.limit as usize).collect())
        })
    }

    fn lookup_artist<'a>(
        &'a self,
        external_id: &'a str,
    ) -> BoxFuture<'a, Result<CatalogArtistDetails>> {
        Box::pin(async move {
            self.check(format!("lookup artist {external_id}"))?;
            let mut artists = self.artists.iter();
            let artist = artists.find(|artist| artist.external_id == external_id);
            let missing = || DsotError::Network(format!("no artist {external_id}"));
            artist.cloned().ok_or_else(missing)
        })
    }
}

/// AC/DC as MusicBrainz knows it, with the id [`id`]`(3)`.
pub fn acdc() -> CatalogArtistDetails {
    CatalogArtistDetails {
        provider: "musicbrainz".into(),
        external_id: id(3),
        mbid: Some(id(3).parse().unwrap()),
        name: "AC/DC".into(),
        sort_name: Some("AC/DC".into()),
        disambiguation: Some("Australian hard rock band".into()),
        aliases: vec!["ACDC".into(), "Acca Dacca".into()],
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
