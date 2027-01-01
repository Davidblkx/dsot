//! Virtual editions: the track list of another release of an album, played from
//! the files that are there already.

mod matching;

use serde::Serialize;

use super::catalog::{ProviderProblem, ask};
use super::library::describe_track;
use super::{App, ReleaseDetails, TrackDetails};
use crate::catalog::text::{normalize, plain_title, similarity};
use crate::catalog::{
    CatalogRelease, CatalogReleaseSummary, CatalogSearchQuery, CatalogTrack, MUSICBRAINZ,
};
use crate::error::Result;
use crate::model::{Artist, EntityId, Mbid, Recording, Release, ReleaseGroup};
use crate::storage::{CreateVirtualEditionRequest, LibraryService};
use matching::SourceTrack;

/// Releases to ask each catalog for that does not know the album.
const SEARCH_LIMIT: u32 = 50;
const SIMILAR: f32 = 0.8;

/// A release of a catalog that may be another edition of an album.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EditionCandidate {
    pub provider: String,
    #[serde(flatten)]
    pub release: CatalogReleaseSummary,
    /// Whether the library has it, so that it cannot be added again.
    pub in_library: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct EditionCandidatesReport {
    /// Oldest first. Those without a date are last.
    pub candidates: Vec<EditionCandidate>,
    /// Catalogs that did not answer.
    pub problems: Vec<ProviderProblem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchConfidence {
    /// The same recording, or one of the same title and length.
    Exact,
    Likely,
    Unmatched,
}

/// A track of an edition with the recording to play for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TrackMatchSuggestion {
    pub catalog_track: CatalogTrack,
    pub suggested_recording_id: Option<EntityId>,
    pub confidence: MatchConfidence,
}

/// What a virtual edition would look like.
#[derive(Debug, Clone, Serialize)]
pub struct VirtualEditionPreview {
    pub provider: String,
    pub catalog_release: CatalogRelease,
    /// What there is to choose from.
    pub source_tracks: Vec<TrackDetails>,
    /// One for each track of the catalog, in its order.
    pub matches: Vec<TrackMatchSuggestion>,
}

/// What to look for in the catalogs.
struct Wanted {
    album: Option<Mbid>,
    query: CatalogSearchQuery,
}

impl App {
    /// Releases of the same album in the catalogs. Fails only if no catalog
    /// answered.
    pub async fn edition_candidates(&self, release: EntityId) -> Result<EditionCandidatesReport> {
        let wanted = self.library(move |library| wanted(library, release));
        let wanted = wanted.await?;
        let mut chain = self.state().catalogs;
        let mut problems = Vec::new();
        let mut found = Vec::new();
        let musicbrainz = chain.providers().find(|p| p.name() == MUSICBRAINZ);
        if let (Some(album), Some(provider)) = (wanted.album, musicbrainz) {
            match provider.list_group_releases(album).await {
                Ok(releases) => {
                    let releases = releases.into_iter();
                    found.extend(releases.map(|release| (MUSICBRAINZ.to_string(), release)));
                }
                Err(error) => {
                    log::warn!("cannot list the releases of an album: {error}");
                    problems.push(ProviderProblem::new(MUSICBRAINZ, &error));
                    let others = self.state().catalogs.without(MUSICBRAINZ);
                    if others.providers().next().is_none() {
                        return Err(error);
                    }
                    chain = others;
                }
            }
        }
        if found.is_empty() {
            let album = wanted.query.album.clone();
            let search = ask(chain, wanted.query, |provider, query| {
                provider.search_releases(query)
            });
            let answers = search.await?;
            problems.extend(answers.problems);
            found = answers.found;
            found.retain(|(_, release)| is_same_album(&release.title, &album));
        }
        found.sort_by_cached_key(|(_, release)| {
            let date = release.release_date.clone();
            (date.is_none(), date)
        });
        let candidates = self.library(move |library| candidates(library, found));
        Ok(EditionCandidatesReport {
            candidates: candidates.await?,
            problems,
        })
    }

    /// Match the tracks of a catalog release with those of a release that is
    /// here. Nothing is saved.
    pub async fn preview_virtual_edition(
        &self,
        source: EntityId,
        provider: &str,
        external_id: &str,
    ) -> Result<VirtualEditionPreview> {
        // Not worth asking a catalog otherwise.
        self.library(move |library| library.require::<Release>(source))
            .await?;
        let chain = self.state().catalogs;
        let provider = chain.get(provider)?;
        let catalog_release = provider.lookup_release(external_id.trim()).await?;
        let provider = provider.name().to_string();
        self.library(move |library| {
            let (source_tracks, known) = source_tracks(library, source)?;
            Ok(VirtualEditionPreview {
                provider,
                matches: matching::suggest(&catalog_release.tracks, &known),
                catalog_release,
                source_tracks,
            })
        })
        .await
    }

    /// Add an edition that plays the files of a release. No file is copied.
    pub async fn create_virtual_edition(
        &self,
        source: EntityId,
        request: CreateVirtualEditionRequest,
    ) -> Result<ReleaseDetails> {
        let create = self.library(move |library| library.create_virtual_edition(source, &request));
        let release = create.await?;
        self.release(release.id).await
    }
}

fn wanted(library: &LibraryService<'_>, release: EntityId) -> Result<Wanted> {
    let release: Release = library.require(release)?;
    let group: ReleaseGroup = library.require(release.release_group_id)?;
    let artist: Option<Artist> = library.get(group.artist_id)?;
    Ok(Wanted {
        album: group.mbid,
        query: CatalogSearchQuery {
            album: plain_title(&group.title).to_string(),
            artist: artist.map(|artist| artist.name),
            limit: SEARCH_LIMIT,
        },
    })
}

/// Catalogs also find albums that merely share a word.
fn is_same_album(found: &str, wanted: &str) -> bool {
    let (found, wanted) = (normalize(plain_title(found)), normalize(wanted));
    found == wanted || similarity(&found, &wanted) >= SIMILAR
}

fn candidates(
    library: &LibraryService<'_>,
    found: Vec<(String, CatalogReleaseSummary)>,
) -> Result<Vec<EditionCandidate>> {
    let found = found.into_iter().map(|(provider, release)| {
        let mbid = match provider.as_str() {
            MUSICBRAINZ => release.external_id.parse().ok(),
            _ => None,
        };
        Ok(EditionCandidate {
            in_library: library.has_catalog_release(mbid, &provider, &release.external_id)?,
            provider,
            release,
        })
    });
    found.collect()
}

fn source_tracks(
    library: &LibraryService<'_>,
    source: EntityId,
) -> Result<(Vec<TrackDetails>, Vec<SourceTrack>)> {
    let (mut tracks, mut known) = (Vec::new(), Vec::new());
    for track in library.tracks_of(source)? {
        let recording: Option<Recording> = library.get(track.recording_id)?;
        let Some(recording) = recording else {
            continue;
        };
        known.push(SourceTrack {
            recording_id: recording.id,
            mbid: recording.mbid,
            title: track.title.clone(),
            duration_ms: recording.duration_ms,
        });
        tracks.push(describe_track(library, track, None)?);
    }
    Ok((tracks, known))
}
