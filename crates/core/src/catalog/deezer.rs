//! Deezer as a [`CatalogProvider`]. It needs no account.

use std::time::Duration;

use reqwest::header::{ACCEPT_LANGUAGE, HeaderMap, HeaderValue};
use serde::Deserialize;
use serde_json::Value;

use super::http::{ApiClient, Reply, RequestPolicy, endpoint, numeric_id};
use super::text::{known_date, present};
use super::{
    CatalogArtist, CatalogProvider, CatalogRecording, CatalogRelease, CatalogReleaseGroup,
    CatalogReleaseSummary, CatalogSearchQuery, CatalogTrack, DEEZER,
};
use crate::config::DeezerConfig;
use crate::error::{DsotError, Result};
use crate::files::BoxFuture;
use crate::model::ReleaseGroupType;

const BASE_URL: &str = "https://api.deezer.com";
/// Deezer allows 50 requests in 5 seconds.
const INTERVAL: Duration = Duration::from_millis(120);
const QUOTA_EXCEEDED: i64 = 4;
const SERVICE_BUSY: i64 = 700;
const NO_DATA: i64 = 800;
/// Tracks to ask for at once, and how many times at most.
const PAGE_SIZE: usize = 500;
const MAX_PAGES: usize = 10;

pub struct DeezerCatalogProvider {
    api: ApiClient,
    base_url: String,
}

impl DeezerCatalogProvider {
    pub fn new(config: &DeezerConfig) -> Self {
        let mut headers = HeaderMap::new();
        // Otherwise "Various Artists" depends on where the user lives.
        headers.insert(ACCEPT_LANGUAGE, HeaderValue::from_static("en"));
        Self {
            api: ApiClient::new(DEEZER, headers, RequestPolicy::every(INTERVAL), inspect),
            base_url: config.base_url.as_deref().unwrap_or(BASE_URL).to_string(),
        }
    }

    #[must_use]
    pub fn with_policy(mut self, policy: RequestPolicy) -> Self {
        self.api.set_policy(policy);
        self
    }

    async fn search(&self, query: &str, limit: u32) -> Result<Vec<Album>> {
        let limit = limit.clamp(1, 100).to_string();
        let query = [("q", query), ("limit", &limit)];
        let url = endpoint(&self.base_url, "/search/album", &query)?;
        let found: Option<Page<Album>> = self.api.get(url).await?;
        Ok(found.map_or_else(Vec::new, |page| page.data))
    }

    /// The tracks with their positions and ISRCs, which the album lacks.
    async fn tracks(&self, id: &str) -> Result<Vec<Track>> {
        let mut tracks = Vec::new();
        let limit = PAGE_SIZE.to_string();
        for _ in 0..MAX_PAGES {
            let start = tracks.len().to_string();
            let query = [("limit", limit.as_str()), ("index", start.as_str())];
            let url = endpoint(&self.base_url, &format!("/album/{id}/tracks"), &query)?;
            let Some(page) = self.api.get::<Page<Track>>(url).await? else {
                break;
            };
            let is_last = page.next.is_none() || page.data.is_empty();
            tracks.extend(page.data);
            if is_last {
                break;
            }
        }
        Ok(tracks)
    }

    async fn lookup(&self, id: &str) -> Result<CatalogRelease> {
        let id = numeric_id(DEEZER, id)?;
        let url = endpoint(&self.base_url, &format!("/album/{id}"), &[])?;
        let missing = || DsotError::NotFound {
            entity: "Deezer album",
            id: id.to_string(),
        };
        let mut album: Album = self.api.get(url).await?.ok_or_else(missing)?;
        let embedded = album.tracks.take().map_or_else(Vec::new, |page| page.data);
        let is_complete = album.nb_tracks.is_none_or(|count| embedded.len() >= count)
            && embedded.iter().all(|track| track.track_position.is_some());
        let tracks = if is_complete {
            embedded
        } else {
            self.tracks(id).await?
        };
        if album.nb_tracks.is_some_and(|count| tracks.len() < count) {
            return Err(self
                .api
                .error(format!("album {id} has an incomplete track list")));
        }
        Ok(convert(album, tracks))
    }
}

impl CatalogProvider for DeezerCatalogProvider {
    fn name(&self) -> &str {
        DEEZER
    }

    fn search_releases<'a>(
        &'a self,
        query: &'a CatalogSearchQuery,
    ) -> BoxFuture<'a, Result<Vec<CatalogReleaseSummary>>> {
        Box::pin(async move {
            let (exact, loose) = queries(query);
            let mut found = self.search(&exact, query.limit).await?;
            if found.is_empty() {
                // A name in quotes must match to the letter.
                found = self.search(&loose, query.limit).await?;
            }
            Ok(found.into_iter().map(summary).collect())
        })
    }

    fn lookup_release<'a>(&'a self, external_id: &'a str) -> BoxFuture<'a, Result<CatalogRelease>> {
        Box::pin(self.lookup(external_id))
    }
}

/// Deezer reports errors with HTTP status 200.
fn inspect(body: &Value) -> Reply {
    let Some(error) = body.get("error") else {
        return Reply::Data;
    };
    let message = error.get("message").and_then(Value::as_str);
    let message = message.unwrap_or("unknown error").to_string();
    match error.get("code").and_then(Value::as_i64) {
        Some(QUOTA_EXCEEDED | SERVICE_BUSY) => Reply::Busy(message),
        Some(NO_DATA) => Reply::Missing,
        _ => Reply::Failed(message),
    }
}

fn queries(query: &CatalogSearchQuery) -> (String, String) {
    let plain = |text: &str| text.replace('"', " ").trim().to_string();
    let album = plain(&query.album);
    match &query.artist {
        Some(artist) => {
            let artist = plain(artist);
            let exact = format!("artist:\"{artist}\" album:\"{album}\"");
            (exact, format!("{artist} {album}"))
        }
        None => (format!("album:\"{album}\""), album),
    }
}

#[derive(Deserialize)]
struct Page<T> {
    data: Vec<T>,
    next: Option<String>,
}

#[derive(Deserialize)]
struct Artist {
    id: u64,
    name: String,
}

#[derive(Deserialize)]
struct Album {
    id: u64,
    title: String,
    upc: Option<String>,
    label: Option<String>,
    release_date: Option<String>,
    record_type: Option<String>,
    nb_tracks: Option<usize>,
    artist: Artist,
    tracks: Option<Page<Track>>,
}

#[derive(Deserialize)]
struct Track {
    id: u64,
    title: String,
    /// In seconds.
    duration: Option<u64>,
    isrc: Option<String>,
    disk_number: Option<u32>,
    track_position: Option<u32>,
    artist: Option<Artist>,
}

fn summary(album: Album) -> CatalogReleaseSummary {
    CatalogReleaseSummary {
        external_id: album.id.to_string(),
        title: album.title,
        artist: present(Some(album.artist.name)),
        release_date: album.release_date.as_deref().and_then(known_date),
        track_count: album.nb_tracks.and_then(|count| u32::try_from(count).ok()),
    }
}

fn convert(album: Album, tracks: Vec<Track>) -> CatalogRelease {
    let artist_id = album.artist.id;
    let tracks = tracks.into_iter().zip(1..).map(|(track, index)| {
        let guest = track.artist.filter(|artist| artist.id != artist_id);
        CatalogTrack {
            mbid: None,
            external_id: Some(track.id.to_string()),
            disc_number: track.disk_number.unwrap_or(1),
            position: track.track_position.unwrap_or(index),
            title: track.title.clone(),
            recording: CatalogRecording {
                mbid: None,
                external_id: Some(track.id.to_string()),
                title: track.title,
                artist: guest.map(artist),
                duration_ms: track.duration.filter(|s| *s > 0).map(|s| s * 1000),
                isrc: present(track.isrc),
            },
        }
    });
    CatalogRelease {
        external_id: album.id.to_string(),
        mbid: None,
        release_group: CatalogReleaseGroup {
            title: album.title.clone(),
            primary_type: album.record_type.as_deref().and_then(group_type),
            ..Default::default()
        },
        title: album.title,
        artist: artist(album.artist),
        release_date: album.release_date.as_deref().and_then(known_date),
        barcode: present(album.upc),
        format: Some("Digital Media".to_string()),
        label: present(album.label),
        tracks: tracks.collect(),
    }
}

fn artist(artist: Artist) -> CatalogArtist {
    CatalogArtist {
        external_id: Some(artist.id.to_string()),
        name: artist.name,
        ..Default::default()
    }
}

fn group_type(record_type: &str) -> Option<ReleaseGroupType> {
    Some(match record_type {
        "album" | "compile" => ReleaseGroupType::Album,
        "single" => ReleaseGroupType::Single,
        "ep" => ReleaseGroupType::Ep,
        _ => return None,
    })
}
