use dsot_core::{app, catalog};

use crate::app::{DsotApp, parse_id};
use crate::error::Result;
use crate::records::{Problem, ReleaseDetails, Track, convert, parse_mbid};

/// A release of a catalog that may be another edition of an album.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EditionCandidate {
    pub provider: String,
    pub external_id: String,
    pub title: String,
    pub release_date: Option<String>,
    pub country: Option<String>,
    pub track_count: Option<u32>,
    pub format: Option<String>,
    pub label: Option<String>,
    /// It cannot be added again.
    pub in_library: bool,
}

impl From<app::EditionCandidate> for EditionCandidate {
    fn from(candidate: app::EditionCandidate) -> Self {
        let release = candidate.release;
        Self {
            provider: candidate.provider,
            external_id: release.external_id,
            title: release.title,
            release_date: release.release_date,
            country: release.country,
            track_count: release.track_count,
            format: release.format,
            label: release.label,
            in_library: candidate.in_library,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EditionCandidatesReport {
    /// Oldest first.
    pub candidates: Vec<EditionCandidate>,
    /// Catalogs that did not answer.
    pub problems: Vec<Problem>,
}

/// An edition of a catalog, without its tracks.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CatalogEdition {
    pub provider: String,
    pub external_id: String,
    pub title: String,
    pub mbid: Option<String>,
    pub release_date: Option<String>,
    pub country: Option<String>,
    pub format: Option<String>,
    pub label: Option<String>,
    pub barcode: Option<String>,
}

fn edition(provider: String, release: catalog::CatalogRelease) -> CatalogEdition {
    CatalogEdition {
        provider,
        external_id: release.external_id,
        title: release.title,
        mbid: release.mbid.map(|mbid| mbid.to_string()),
        release_date: release.release_date,
        country: release.country,
        format: release.format,
        label: release.label,
        barcode: release.barcode,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MatchConfidence {
    Exact,
    Likely,
    Unmatched,
}

/// A track of an edition with the recording to play for it.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TrackMatch {
    pub disc_number: u32,
    pub position: u32,
    pub title: String,
    pub duration_ms: Option<u64>,
    pub suggested_recording_id: Option<String>,
    pub confidence: MatchConfidence,
}

impl From<app::TrackMatchSuggestion> for TrackMatch {
    fn from(found: app::TrackMatchSuggestion) -> Self {
        let track = found.catalog_track;
        Self {
            disc_number: track.disc_number,
            position: track.position,
            title: track.title,
            duration_ms: track.recording.duration_ms,
            suggested_recording_id: found.suggested_recording_id.map(|id| id.to_string()),
            confidence: match found.confidence {
                app::MatchConfidence::Exact => MatchConfidence::Exact,
                app::MatchConfidence::Likely => MatchConfidence::Likely,
                app::MatchConfidence::Unmatched => MatchConfidence::Unmatched,
            },
        }
    }
}

/// What a virtual edition would look like.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct VirtualEditionPreview {
    pub edition: CatalogEdition,
    /// What there is to choose from.
    pub source_tracks: Vec<Track>,
    /// All tracks of the edition.
    pub matches: Vec<TrackMatch>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct VirtualTrackInput {
    pub disc_number: u32,
    pub position: u32,
    pub title: String,
    /// Without one, the track is listed but silent.
    pub recording_id: Option<String>,
    #[uniffi(default = None)]
    pub duration_ms: Option<u64>,
}

#[uniffi::export]
impl DsotApp {
    /// Other releases of the album in the catalogs.
    pub fn edition_candidates(&self, release_id: String) -> Result<EditionCandidatesReport> {
        let found = self.app.edition_candidates(parse_id(&release_id)?);
        let found = self.run(found)?;
        Ok(EditionCandidatesReport {
            candidates: convert(found.candidates),
            problems: convert(found.problems),
        })
    }

    /// Match the tracks of an edition with those of a release. Nothing is
    /// saved.
    pub fn preview_virtual_edition(
        &self,
        release_id: String,
        provider: String,
        external_id: String,
    ) -> Result<VirtualEditionPreview> {
        let id = parse_id(&release_id)?;
        let preview = self
            .app
            .preview_virtual_edition(id, &provider, &external_id);
        let preview = self.run(preview)?;
        Ok(VirtualEditionPreview {
            edition: edition(preview.provider, preview.catalog_release),
            source_tracks: convert(preview.source_tracks),
            matches: convert(preview.matches),
        })
    }

    /// Add an edition that plays the files of a release. No file is copied.
    pub fn create_virtual_edition(
        &self,
        release_id: String,
        edition: CatalogEdition,
        tracks: Vec<VirtualTrackInput>,
        set_as_default: bool,
    ) -> Result<ReleaseDetails> {
        let tracks = tracks.into_iter().map(|track| {
            Ok(app::VirtualTrackInput {
                disc_number: track.disc_number,
                position: track.position,
                title: track.title,
                recording_id: track.recording_id.as_deref().map(parse_id).transpose()?,
                duration_ms: track.duration_ms,
            })
        });
        let request = app::CreateVirtualEditionRequest {
            title: edition.title,
            release_date: edition.release_date,
            country: edition.country,
            format: edition.format,
            label: edition.label,
            barcode: edition.barcode,
            mbid: edition.mbid.as_deref().map(parse_mbid).transpose()?,
            provider: Some(edition.provider),
            external_id: Some(edition.external_id),
            tracks: tracks.collect::<Result<_>>()?,
            set_as_default,
        };
        let created = self
            .app
            .create_virtual_edition(parse_id(&release_id)?, request);
        self.run(created).map(Into::into)
    }
}
