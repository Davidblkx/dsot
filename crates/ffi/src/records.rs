//! Entries of the library.

use dsot_core::{app, model, storage};

use crate::albums::ArtistDiscography;
use crate::composers::Composer;
use crate::playlists::Playlist;

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Artist {
    pub id: String,
    pub name: String,
    pub sort_name: Option<String>,
    pub disambiguation: Option<String>,
    #[uniffi(default = None)]
    pub mbid: Option<String>,
}

impl From<model::Artist> for Artist {
    fn from(artist: model::Artist) -> Self {
        Self {
            id: artist.id.to_string(),
            name: artist.name,
            sort_name: artist.sort_name,
            disambiguation: artist.disambiguation,
            mbid: artist.mbid.map(|mbid| mbid.to_string()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ReleaseGroup {
    pub id: String,
    pub artist_id: String,
    pub title: String,
    /// Like `album`.
    pub primary_type: String,
    /// When the music first came out.
    #[uniffi(default = None)]
    pub first_release_year: Option<i32>,
    /// The release that opens for the album, if one was chosen.
    #[uniffi(default = None)]
    pub default_release_id: Option<String>,
}

impl From<model::ReleaseGroup> for ReleaseGroup {
    fn from(group: model::ReleaseGroup) -> Self {
        Self {
            id: group.id.to_string(),
            artist_id: group.artist_id.to_string(),
            title: group.title,
            primary_type: group.primary_type.into(),
            first_release_year: group.first_release_year,
            default_release_id: group.default_release_id.map(|id| id.to_string()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Release {
    pub id: String,
    pub release_group_id: String,
    pub title: String,
    /// `YYYY`, `YYYY-MM` or `YYYY-MM-DD`.
    pub release_date: Option<String>,
    pub format: Option<String>,
    pub label: Option<String>,
    pub barcode: Option<String>,
    #[uniffi(default = None)]
    pub country: Option<String>,
    /// Set for a virtual edition, which plays the files of this release.
    #[uniffi(default = None)]
    pub derived_from_release_id: Option<String>,
}

impl From<model::Release> for Release {
    fn from(release: model::Release) -> Self {
        Self {
            id: release.id.to_string(),
            release_group_id: release.release_group_id.to_string(),
            title: release.title,
            release_date: release.release_date,
            format: release.format,
            label: release.label,
            barcode: release.barcode,
            country: release.country,
            derived_from_release_id: release.derived_from_release_id.map(|id| id.to_string()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Track {
    pub id: String,
    pub release_id: String,
    pub recording_id: String,
    pub disc_number: u32,
    pub position: u32,
    pub title: String,
    /// Only known for the tracks of [`ReleaseDetails`].
    pub duration_ms: Option<u64>,
    /// Only for the tracks of [`ReleaseDetails`], if it is not the artist of
    /// the release.
    pub artist: Option<String>,
    /// The best file of it. Only known for the tracks of [`ReleaseDetails`].
    #[uniffi(default = None)]
    pub playable_asset_id: Option<String>,
}

impl From<model::Track> for Track {
    fn from(track: model::Track) -> Self {
        Self {
            id: track.id.to_string(),
            release_id: track.release_id.to_string(),
            recording_id: track.recording_id.to_string(),
            disc_number: track.disc_number,
            position: track.position,
            title: track.title,
            duration_ms: None,
            artist: None,
            playable_asset_id: None,
        }
    }
}

impl From<app::TrackDetails> for Track {
    fn from(details: app::TrackDetails) -> Self {
        Self {
            duration_ms: details.duration_ms,
            artist: details.artist,
            playable_asset_id: details.playable_asset_id.map(|id| id.to_string()),
            ..details.track.into()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Recording {
    pub id: String,
    pub title: String,
    pub duration_ms: Option<u64>,
}

impl From<model::Recording> for Recording {
    fn from(recording: model::Recording) -> Self {
        Self {
            id: recording.id.to_string(),
            title: recording.title,
            duration_ms: recording.duration_ms,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ArtistDetails {
    pub artist: Artist,
    pub aliases: Vec<String>,
    pub release_groups: Vec<ReleaseGroup>,
    /// The same albums by kind, and those of others the artist is on.
    pub discography: ArtistDiscography,
}

impl From<app::ArtistDetails> for ArtistDetails {
    fn from(details: app::ArtistDetails) -> Self {
        Self {
            artist: details.artist.into(),
            aliases: details.aliases.into_iter().map(|a| a.name).collect(),
            release_groups: convert(details.release_groups),
            discography: details.discography.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ReleaseDetails {
    pub release: Release,
    /// `None` if it was deleted.
    pub artist: Option<Artist>,
    pub tracks: Vec<Track>,
    /// The album it is an edition of. `None` if it was deleted.
    #[uniffi(default = None)]
    pub release_group: Option<ReleaseGroup>,
    /// All releases of the album with this one, oldest first.
    #[uniffi(default = [])]
    pub editions: Vec<Release>,
    /// Whose files a virtual edition plays. `None` if it was deleted.
    #[uniffi(default = None)]
    pub derived_from: Option<Release>,
    #[uniffi(default = [])]
    pub composers: Vec<Composer>,
    /// Artists who take part in the album, apart from the main one.
    #[uniffi(default = [])]
    pub contributors: Vec<Artist>,
}

impl From<app::ReleaseDetails> for ReleaseDetails {
    fn from(details: app::ReleaseDetails) -> Self {
        Self {
            release: details.release.into(),
            artist: details.artist.map(Into::into),
            tracks: convert(details.tracks),
            release_group: details.release_group.map(Into::into),
            editions: convert(details.editions),
            derived_from: details.derived_from.map(Into::into),
            composers: convert(details.composers),
            contributors: convert(details.contributors),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RecordingDetails {
    pub recording: Recording,
    pub artist: Option<Artist>,
    /// Where it can be found.
    pub releases: Vec<Release>,
    /// The best file of it, if there is any.
    #[uniffi(default = None)]
    pub playable_asset_id: Option<String>,
}

impl From<app::RecordingDetails> for RecordingDetails {
    fn from(details: app::RecordingDetails) -> Self {
        Self {
            recording: details.recording.into(),
            artist: details.artist.map(Into::into),
            releases: convert(details.releases),
            playable_asset_id: details.playable_asset_id.map(|id| id.to_string()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SearchResults {
    pub artists: Vec<Artist>,
    pub release_groups: Vec<ReleaseGroup>,
    pub releases: Vec<Release>,
    pub recordings: Vec<Recording>,
    pub tracks: Vec<Track>,
    /// Recordings among these, or on these tracks, that have a file.
    #[uniffi(default = [])]
    pub playable_recordings: Vec<String>,
    #[uniffi(default = [])]
    pub composers: Vec<Composer>,
    #[uniffi(default = [])]
    pub playlists: Vec<Playlist>,
}

impl From<storage::SearchResults> for SearchResults {
    fn from(found: storage::SearchResults) -> Self {
        let playable = found.playable_recordings.iter().map(ToString::to_string);
        Self {
            playable_recordings: playable.collect(),
            artists: convert(found.artists),
            composers: convert(found.composers),
            playlists: convert(found.playlists),
            release_groups: convert(found.release_groups),
            releases: convert(found.releases),
            recordings: convert(found.recordings),
            tracks: convert(found.tracks),
        }
    }
}

/// Something that did not work, and why.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Problem {
    /// A path, name or id.
    pub item: String,
    pub reason: String,
}

pub(crate) fn convert<T, U: From<T>>(items: Vec<T>) -> Vec<U> {
    items.into_iter().map(Into::into).collect()
}

/// Counts fit into any integer of the other languages.
pub(crate) fn count(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

impl From<app::ProviderProblem> for Problem {
    fn from(problem: app::ProviderProblem) -> Self {
        Self {
            item: problem.provider,
            reason: problem.message,
        }
    }
}

pub(crate) fn parse_mbid(text: &str) -> crate::error::Result<model::Mbid> {
    Ok(text.parse::<model::Mbid>()?)
}
