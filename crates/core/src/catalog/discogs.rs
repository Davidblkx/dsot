//! Discogs as a [`CatalogProvider`]. It needs a personal access token.

mod types;

use std::time::Duration;

use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue, USER_AGENT};
use serde_json::Value;

use super::discogs_pos::{duration_ms, places};
use super::http::{ApiClient, Reply, RequestPolicy, endpoint, numeric_id};
use super::text::{known_date, other_names, present};
use super::{
    CatalogArtist, CatalogArtistDetails, CatalogArtistQuery, CatalogArtistSummary, CatalogProvider,
    CatalogRecording, CatalogRelease, CatalogReleaseGroup, CatalogReleaseSummary,
    CatalogSearchQuery, CatalogTrack, DISCOGS,
};
use crate::config::DiscogsConfig;
use crate::error::{DsotError, Result};
use crate::files::BoxFuture;
use types::{Artist, Credit, Found, Release, SearchPage, listed_tracks};

const BASE_URL: &str = "https://api.discogs.com";
const AGENT: &str = concat!(
    "dsot/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/Davidblkx/dsot)"
);
/// Discogs allows 60 requests per minute.
const INTERVAL: Duration = Duration::from_millis(1050);
/// What Discogs and everyone else call the artist of a compilation.
const VARIOUS: &str = "Various";
const VARIOUS_ARTISTS: &str = "Various Artists";

pub(super) const TOKEN_HINT: &str = "it needs a personal access token: set DSOT_DISCOGS_TOKEN, \
     or `token` below [catalog.discogs] in the configuration";

pub struct DiscogsCatalogProvider {
    api: ApiClient,
    base_url: String,
    is_configured: bool,
}

impl DiscogsCatalogProvider {
    pub fn new(config: &DiscogsConfig) -> Self {
        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, HeaderValue::from_static(AGENT));
        let token = config.token.as_ref().map(|token| token.expose().trim());
        let token = token.filter(|token| !token.is_empty());
        let value = token.map(|token| HeaderValue::from_str(&format!("Discogs token={token}")));
        let is_configured = match value {
            Some(Ok(mut value)) => {
                value.set_sensitive(true);
                headers.insert(AUTHORIZATION, value);
                true
            }
            Some(Err(_)) => {
                log::warn!("the Discogs token has characters that no token has");
                false
            }
            None => false,
        };
        let policy = RequestPolicy::every(INTERVAL);
        Self {
            api: ApiClient::new(DISCOGS, headers, policy, inspect),
            base_url: config.base_url.as_deref().unwrap_or(BASE_URL).to_string(),
            is_configured,
        }
    }

    #[must_use]
    pub fn with_policy(mut self, policy: RequestPolicy) -> Self {
        self.api.set_policy(policy);
        self
    }

    /// Whether there is a token.
    pub const fn is_configured(&self) -> bool {
        self.is_configured
    }

    fn require_token(&self) -> Result<()> {
        if self.is_configured {
            return Ok(());
        }
        Err(self.api.error(TOKEN_HINT))
    }

    async fn search(&self, query: &CatalogSearchQuery) -> Result<Vec<CatalogReleaseSummary>> {
        self.require_token()?;
        let limit = query.limit.clamp(1, 100).to_string();
        let mut params = vec![
            ("type", "release"),
            ("release_title", query.album.as_str()),
            ("per_page", limit.as_str()),
        ];
        if let Some(artist) = &query.artist {
            let is_various = artist.eq_ignore_ascii_case(VARIOUS_ARTISTS);
            params.push(("artist", if is_various { VARIOUS } else { artist }));
        }
        let url = endpoint(&self.base_url, "/database/search", &params)?;
        let found: Option<SearchPage> = self.api.get(url).await?;
        let found = found.map_or_else(Vec::new, |page| page.results);
        Ok(found.into_iter().map(summary).collect())
    }

    async fn lookup(&self, id: &str) -> Result<CatalogRelease> {
        self.require_token()?;
        let id = numeric_id(DISCOGS, id)?;
        let url = endpoint(&self.base_url, &format!("/releases/{id}"), &[])?;
        let missing = || DsotError::NotFound {
            entity: "Discogs release",
            id: id.to_string(),
        };
        let release: Release = self.api.get(url).await?.ok_or_else(missing)?;
        Ok(convert(release))
    }

    async fn find_artists(&self, query: &CatalogArtistQuery) -> Result<Vec<CatalogArtistSummary>> {
        self.require_token()?;
        let limit = query.limit.clamp(1, 100).to_string();
        let params = [
            ("type", "artist"),
            ("q", query.name.as_str()),
            ("per_page", &limit),
        ];
        let url = endpoint(&self.base_url, "/database/search", &params)?;
        let found: Option<SearchPage> = self.api.get(url).await?;
        let found = found.map_or_else(Vec::new, |page| page.results).into_iter();
        let summary = |found: Found| CatalogArtistSummary {
            provider: DISCOGS.to_string(),
            external_id: found.id.to_string(),
            name: artist_name(&found.title),
            ..Default::default()
        };
        Ok(found.map(summary).collect())
    }

    async fn artist(&self, id: &str) -> Result<CatalogArtistDetails> {
        self.require_token()?;
        let id = numeric_id(DISCOGS, id)?;
        let url = endpoint(&self.base_url, &format!("/artists/{id}"), &[])?;
        let artist: Option<Artist> = self.api.get(url).await?;
        let artist = artist.ok_or_else(|| DsotError::NotFound {
            entity: "Discogs artist",
            id: id.to_string(),
        })?;
        let name = artist_name(&artist.name);
        Ok(CatalogArtistDetails {
            provider: DISCOGS.to_string(),
            external_id: artist.id.to_string(),
            aliases: other_names(&name, artist.namevariations),
            name,
            ..Default::default()
        })
    }
}

impl CatalogProvider for DiscogsCatalogProvider {
    fn name(&self) -> &str {
        DISCOGS
    }

    fn search_releases<'a>(
        &'a self,
        query: &'a CatalogSearchQuery,
    ) -> BoxFuture<'a, Result<Vec<CatalogReleaseSummary>>> {
        Box::pin(self.search(query))
    }

    fn lookup_release<'a>(&'a self, external_id: &'a str) -> BoxFuture<'a, Result<CatalogRelease>> {
        Box::pin(self.lookup(external_id))
    }

    fn search_artists<'a>(
        &'a self,
        query: &'a CatalogArtistQuery,
    ) -> BoxFuture<'a, Result<Vec<CatalogArtistSummary>>> {
        Box::pin(self.find_artists(query))
    }

    fn lookup_artist<'a>(
        &'a self,
        external_id: &'a str,
    ) -> BoxFuture<'a, Result<CatalogArtistDetails>> {
        Box::pin(self.artist(external_id))
    }
}

/// Discogs reports errors with the HTTP status only.
fn inspect(_: &Value) -> Reply {
    Reply::Data
}

/// Without the number that tells apart artists of the same name.
fn artist_name(name: &str) -> String {
    let name = name.trim();
    let plain = name.strip_suffix(')').and_then(|rest| {
        let (plain, number) = rest.rsplit_once(" (")?;
        let is_number = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
        is_number.then_some(plain)
    });
    match plain.unwrap_or(name) {
        VARIOUS => VARIOUS_ARTISTS.to_string(),
        name => name.to_string(),
    }
}

fn artist(credit: &Credit) -> CatalogArtist {
    CatalogArtist {
        external_id: credit.id.filter(|id| *id > 0).map(|id| id.to_string()),
        name: artist_name(&credit.name),
        ..Default::default()
    }
}

/// The title of a result includes the artist: `Low - Trust`.
fn summary(found: Found) -> CatalogReleaseSummary {
    let (artist, title) = match found.title.split_once(" - ") {
        Some((artist, title)) => (Some(artist_name(artist)), title.trim().to_string()),
        None => (None, found.title),
    };
    CatalogReleaseSummary {
        external_id: found.id.to_string(),
        title,
        artist,
        release_date: found.year.as_deref().and_then(known_date),
        track_count: None,
        country: present(found.country),
        format: present(found.format.into_iter().next()),
        label: present(found.label.into_iter().next()),
    }
}

fn convert(release: Release) -> CatalogRelease {
    let listed = listed_tracks(release.tracklist);
    let places = places(listed.iter().map(|track| track.position.as_str()));
    let release_artist = release.artists.first().map(artist);
    let release_artist = release_artist.unwrap_or_else(|| CatalogArtist {
        name: "Unknown Artist".to_string(),
        ..Default::default()
    });
    let tracks = listed.iter().zip(places).map(|(track, place)| {
        let by = track.artists.first().map(artist);
        CatalogTrack {
            disc_number: place.0,
            position: place.1,
            title: track.title.clone(),
            recording: CatalogRecording {
                title: track.title.clone(),
                artist: by.filter(|artist| *artist != release_artist),
                duration_ms: duration_ms(&track.duration),
                ..Default::default()
            },
            ..Default::default()
        }
    });
    let tracks = tracks.collect();
    let id = release.id.to_string();
    // Releases without a master are the only one of their album.
    let master = release.master_id.filter(|master| *master > 0);
    let group_id = master.map_or_else(|| format!("release:{id}"), |master| master.to_string());
    let year = release.year.filter(|year| *year > 0);
    let released = release.released.as_deref().and_then(known_date);
    let mut formats: Vec<_> = release.formats.into_iter().map(|f| f.name).collect();
    formats.dedup();
    let is_barcode = |kind: &str| kind.eq_ignore_ascii_case("barcode");
    let mut identifiers = release.identifiers.into_iter();
    let barcode = identifiers.find(|identifier| is_barcode(&identifier.kind));
    CatalogRelease {
        external_id: id,
        mbid: None,
        release_group: CatalogReleaseGroup {
            external_id: Some(group_id),
            title: release.title.clone(),
            ..Default::default()
        },
        title: release.title,
        artist: release_artist,
        release_date: released.or_else(|| year.map(|year| year.to_string())),
        barcode: present(barcode.map(|barcode| digits(&barcode.value))),
        format: present(Some(formats.join(" + "))),
        label: present(release.labels.into_iter().next().map(|label| label.name)),
        country: present(release.country),
        tracks,
    }
}

/// Barcodes are printed, and often written down, in groups of digits.
fn digits(barcode: &str) -> String {
    barcode.chars().filter(char::is_ascii_digit).collect()
}
