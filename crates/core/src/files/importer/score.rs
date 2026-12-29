//! Decides which release an album is, using any catalog.

use serde::Serialize;

use super::align::align;
use super::pressing::{choose, is_same_album};
use super::{AlbumGroup, ProbedFile};
use crate::catalog::text::{ratio, similarity};
use crate::catalog::{
    CatalogProvider, CatalogRelease, CatalogReleaseSummary, CatalogSearchQuery, CatalogTrack,
    MUSICBRAINZ,
};
use crate::error::Result;

/// Lowest score accepted without asking.
pub const DEFAULT_MIN_CONFIDENCE: f32 = 0.85;
/// Closer releases than this cannot be told apart, which only matters if they
/// are not pressings of the same album.
pub const MIN_RUNNER_UP_MARGIN: f32 = 0.05;

const TRACK_COUNT_WEIGHT: f32 = 0.30;
const ALBUM_WEIGHT: f32 = 0.25;
const ARTIST_WEIGHT: f32 = 0.15;
const TRACKS_WEIGHT: f32 = 0.30;
/// Score of something nothing is known about.
const NEUTRAL: f32 = 0.5;

/// Search results to choose the candidates from.
const SEARCH_LIMIT: u32 = 25;
/// Candidates whose tracks are looked up, each with a request.
const LOOKUP_LIMIT: usize = 5;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScoredCandidate {
    /// Name of the catalog it is from.
    pub provider: String,
    pub external_id: String,
    pub title: String,
    pub artist: String,
    pub release_date: Option<String>,
    pub track_count: usize,
    /// From 0 to 1.
    pub score: f32,
}

impl ScoredCandidate {
    /// Names the release for a later import, like `deezer:302127`.
    pub fn reference(&self) -> String {
        format!("{}:{}", self.provider, self.external_id)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MatchDecision {
    Matched {
        /// Name of the catalog the release is from.
        provider: String,
        release: Box<CatalogRelease>,
        score: f32,
        /// Index in `release.tracks` for every file of the group.
        track_map: Vec<usize>,
    },
    /// Several different albums fit equally well. Best first, as below.
    Ambiguous {
        candidates: Vec<ScoredCandidate>,
    },
    /// None fits well enough.
    Unmatched {
        candidates: Vec<ScoredCandidate>,
    },
    ProviderError(String),
}

/// How well a release fits an album, from 0 to 1.
pub fn score_release(group: &AlbumGroup, release: &CatalogRelease) -> f32 {
    let count = match group.tracks.len().abs_diff(release.tracks.len()) {
        0 => 1.0,
        1 => 0.3,
        _ => 0.0,
    };
    let artist = group.artist_hint.as_ref();
    let artist = artist.map_or(NEUTRAL, |name| similarity(name, &release.artist.name));
    let pairs = align(&group.tracks, release);
    let pairs = pairs.iter().zip(&group.tracks);
    let fits = pairs.map(|(index, file)| {
        let track = index.and_then(|index| release.tracks.get(index));
        track.map_or(0.0, |track| track_fit(file, track))
    });
    let tracks = fits.sum::<f32>() / ratio(group.tracks.len().max(1), 1);
    TRACK_COUNT_WEIGHT * count
        + ALBUM_WEIGHT * similarity(&group.album_hint, &release.title)
        + ARTIST_WEIGHT * artist
        + TRACKS_WEIGHT * tracks
}

fn track_fit(file: &ProbedFile, track: &CatalogTrack) -> f32 {
    let title = file.tags.title.as_ref();
    let title = title.map(|title| similarity(title, &track.title));
    let durations = file.asset.duration_ms.zip(track.recording.duration_ms);
    let duration = durations.map(|(a, b)| duration_fit(a.abs_diff(b)));
    match (title, duration) {
        (Some(title), Some(duration)) => f32::midpoint(title, duration),
        (Some(one), None) | (None, Some(one)) => one,
        (None, None) => NEUTRAL,
    }
}

/// Exact up to 3 seconds, then falling to nothing at 15.
fn duration_fit(difference_ms: u64) -> f32 {
    let beyond = usize::try_from(difference_ms.saturating_sub(3_000)).unwrap_or(usize::MAX);
    1.0 - ratio(beyond.min(12_000), 12_000)
}

/// Find the release of an album in one catalog. A MusicBrainz release named by
/// the files themselves is trusted if its tracks fit; otherwise search results
/// are compared.
pub async fn match_album_group(
    group: &AlbumGroup,
    provider: &dyn CatalogProvider,
    min_confidence: f32,
) -> MatchDecision {
    let mut pool = Vec::new();
    if provider.name() == MUSICBRAINZ {
        match by_hint(group, provider).await {
            Hint::Matched(decision) => return *decision,
            Hint::Candidate(release) => pool.push(*release),
            Hint::None => {}
        }
    }
    by_search(group, provider, pool, min_confidence).await
}

/// What the release id in the files is worth.
pub(super) enum Hint {
    Matched(Box<MatchDecision>),
    /// It exists, but does not have the tracks.
    Candidate(Box<CatalogRelease>),
    None,
}

pub(super) async fn by_hint(group: &AlbumGroup, musicbrainz: &dyn CatalogProvider) -> Hint {
    let Some(mbid) = group.release_mbid_hint else {
        return Hint::None;
    };
    match musicbrainz.lookup_release(&mbid.to_string()).await {
        Ok(release) => {
            let track_map = complete_map(group, &release);
            if group.tracks.len() == release.tracks.len()
                && let Some(track_map) = track_map
            {
                return Hint::Matched(Box::new(MatchDecision::Matched {
                    provider: musicbrainz.name().to_string(),
                    release: Box::new(release),
                    score: 1.0,
                    track_map,
                }));
            }
            Hint::Candidate(Box::new(release))
        }
        // The id may be outdated, so other releases are still considered.
        Err(error) => {
            log::info!("cannot look up release {mbid}: {error}");
            Hint::None
        }
    }
}

/// Compare the search results of a catalog, and the releases in `pool`.
pub(super) async fn by_search(
    group: &AlbumGroup,
    provider: &dyn CatalogProvider,
    mut pool: Vec<CatalogRelease>,
    min_confidence: f32,
) -> MatchDecision {
    match add_candidates(group, provider, &mut pool).await {
        Ok(()) => decide(group, provider.name(), pool, min_confidence),
        Err(error) => MatchDecision::ProviderError(error.to_string()),
    }
}

/// The track of every file, or `None` if some have none.
pub(super) fn complete_map(group: &AlbumGroup, release: &CatalogRelease) -> Option<Vec<usize>> {
    align(&group.tracks, release).into_iter().collect()
}

/// Any failure counts: without one of the candidates, a wrong one could look
/// like the only choice.
async fn add_candidates(
    group: &AlbumGroup,
    provider: &dyn CatalogProvider,
    pool: &mut Vec<CatalogRelease>,
) -> Result<()> {
    let query = CatalogSearchQuery {
        album: group.album_hint.clone(),
        artist: group.artist_hint.clone(),
        limit: SEARCH_LIMIT,
    };
    let mut found = provider.search_releases(&query).await?;
    // Keeps the order of the provider among equals.
    let distance = |summary: &CatalogReleaseSummary| {
        let count = summary.track_count.and_then(|n| usize::try_from(n).ok());
        count.map_or(usize::MAX, |count| count.abs_diff(group.tracks.len()))
    };
    found.sort_by_key(distance);
    for summary in found.iter().take(LOOKUP_LIMIT) {
        if pool.iter().all(|r| r.external_id != summary.external_id) {
            pool.push(provider.lookup_release(&summary.external_id).await?);
        }
    }
    Ok(())
}

fn decide(
    group: &AlbumGroup,
    provider: &str,
    pool: Vec<CatalogRelease>,
    min_confidence: f32,
) -> MatchDecision {
    let scored = pool.into_iter().map(|r| (score_release(group, &r), r));
    let mut scored: Vec<_> = scored.collect();
    scored.sort_by(|(a, _), (b, _)| b.total_cmp(a));
    let summaries = scored.iter().map(|(score, release)| ScoredCandidate {
        provider: provider.to_string(),
        external_id: release.external_id.clone(),
        title: release.title.clone(),
        artist: release.artist.name.clone(),
        release_date: release.release_date.clone(),
        track_count: release.tracks.len(),
        score: *score,
    });
    let candidates: Vec<_> = summaries.collect();
    let Some((best_score, best)) = scored.first() else {
        return MatchDecision::Unmatched { candidates };
    };
    // Whatever the score, files without a track cannot be imported.
    if *best_score < min_confidence || complete_map(group, best).is_none() {
        return MatchDecision::Unmatched { candidates };
    }
    let is_close = |score: f32| best_score - score < MIN_RUNNER_UP_MARGIN;
    let close = scored.iter().take_while(|(score, _)| is_close(*score));
    let mut pressings = Vec::new();
    for (score, release) in close {
        if !is_same_album(best, release) {
            return MatchDecision::Ambiguous { candidates };
        }
        if *score >= min_confidence
            && let Some(track_map) = complete_map(group, release)
        {
            pressings.push((*score, release, track_map));
        }
    }
    let releases: Vec<_> = pressings.iter().map(|(_, release, _)| *release).collect();
    let Some(chosen) = choose(group, &releases) else {
        return MatchDecision::Unmatched { candidates };
    };
    let (score, release, track_map) = pressings.swap_remove(chosen);
    MatchDecision::Matched {
        provider: provider.to_string(),
        release: Box::new(release.clone()),
        score,
        track_map,
    }
}
