//! What the files of an album are in the library.

use super::commit::ImportedAlbum;
use super::{AlbumGroup, ProbedFile};
use crate::catalog::{CatalogRelease, save_catalog_release};
use crate::error::{DsotError, Result};
use crate::files::layout::LayoutFields;
use crate::files::{AudioTags, matcher, naming};
use crate::model::Recording;
use crate::storage::{LibraryService, Placement};

const VARIOUS_ARTISTS: &str = "Various Artists";

/// Where the metadata of an album comes from.
pub(super) enum Source {
    Release {
        /// Name of the catalog.
        provider: String,
        release: Box<CatalogRelease>,
        score: Option<f32>,
        /// Index in `release.tracks` for every file.
        track_map: Vec<usize>,
    },
    Tags,
}

/// What the library calls a file.
pub(super) struct Entry {
    pub recording: Recording,
    pub placement: Option<Placement>,
}

/// Store what an album is made of. One entry for every file.
pub(super) fn save_entries(
    library: &mut LibraryService<'_>,
    group: &AlbumGroup,
    source: &Source,
) -> Result<Vec<Entry>> {
    let Source::Release {
        provider,
        release,
        track_map,
        ..
    } = source
    else {
        let files = group.tracks.iter();
        return files
            .map(|file| link_by_tags(library, group, file))
            .collect();
    };
    let saved = save_catalog_release(library, provider, release)?;
    let tracks = track_map
        .iter()
        .filter_map(|index| saved.tracks.get(*index));
    let entries = tracks.map(|(track, recording)| Entry {
        recording: recording.clone(),
        placement: Some(Placement {
            track: track.clone(),
            release: saved.release.clone(),
            group: saved.release_group.clone(),
        }),
    });
    Ok(entries.collect())
}

pub(super) fn describe(group: &AlbumGroup, source: &Source) -> ImportedAlbum {
    let (title, artist, external_id, score) = match source {
        Source::Release { release, score, .. } => (
            release.title.clone(),
            Some(release.artist.name.clone()),
            Some(release.external_id.clone()),
            *score,
        ),
        Source::Tags => (
            group.album_hint.clone(),
            group.artist_hint.clone(),
            None,
            None,
        ),
    };
    let provider = match source {
        Source::Release { provider, .. } => Some(provider.clone()),
        Source::Tags => None,
    };
    ImportedAlbum {
        provider,
        source_dir: group.source_dir.clone(),
        title,
        artist,
        external_id,
        score,
        release_id: None,
        files: Vec::new(),
        errors: Vec::new(),
        recording_id: None,
    }
}

/// The tags of a file, with what the rest of its album tells about it.
fn completed_tags(group: &AlbumGroup, file: &ProbedFile) -> AudioTags {
    let mut tags = file.tags.clone();
    if tags.title.is_none() {
        let stem = file.path.file_stem().unwrap_or_default();
        tags.title = Some(stem.to_string_lossy().into_owned());
    }
    if tags.album.is_some() && tags.album_artist.is_none() {
        // One album artist for all, or guests would get albums of their own.
        let is_same = tags.artist == group.artist_hint;
        tags.album_artist_mbid = tags.artist_mbid.filter(|_| is_same);
        let artist = group.artist_hint.as_deref().unwrap_or(VARIOUS_ARTISTS);
        tags.album_artist = Some(artist.to_string());
    }
    tags
}

fn link_by_tags(
    library: &mut LibraryService<'_>,
    group: &AlbumGroup,
    file: &ProbedFile,
) -> Result<Entry> {
    let tags = completed_tags(group, file);
    let known = library.find_asset_by_blake3(&file.asset.blake3)?;
    let known = known.map(|asset| naming::recording_of(library, &asset));
    let recording = match known.transpose()?.flatten() {
        Some(recording) => recording,
        None => {
            let id = matcher::link(library, &file.asset, &tags, "")?;
            let missing = || DsotError::InvalidAudio("nothing to call the file".to_string());
            library.require(id.ok_or_else(missing)?)?
        }
    };
    let mut placements = library.placements_of(recording.id)?;
    let album = tags.album.as_deref().unwrap_or_default();
    let named = placements
        .iter()
        .position(|p| matcher::same(&p.release.title, album));
    let placement = (!placements.is_empty()).then(|| placements.swap_remove(named.unwrap_or(0)));
    Ok(Entry {
        recording,
        placement,
    })
}

/// What the layout would get, without saving anything.
pub(super) fn planned_fields(group: &AlbumGroup, index: usize, source: &Source) -> LayoutFields {
    let file = &group.tracks[index];
    let ext = file.asset.codec.file_extension().to_string();
    if let Source::Release {
        release, track_map, ..
    } = source
    {
        let track = &release.tracks[track_map[index]];
        return LayoutFields {
            artist: Some(release.artist.name.clone()),
            album_artist: Some(release.artist.name.clone()),
            album: Some(release.release_group.title.clone()),
            release_date: release.release_date.clone(),
            disc: track.disc_number,
            disc_count: release
                .tracks
                .iter()
                .map(|t| t.disc_number)
                .max()
                .unwrap_or(0),
            track: track.position,
            title: Some(track.title.clone()),
            ext,
        };
    }
    let tags = completed_tags(group, file);
    let artist = tags.album_artist.or(tags.artist);
    let discs = group.tracks.iter().filter_map(|file| file.tags.disc);
    LayoutFields {
        artist: artist.clone(),
        album_artist: artist,
        // Without an album there is no track to number either.
        track: tags.track.filter(|_| tags.album.is_some()).unwrap_or(0),
        album: tags.album,
        release_date: tags.date,
        disc: tags.disc.unwrap_or(1),
        disc_count: discs.max().unwrap_or(0),
        title: tags.title,
        ext,
    }
}
