//! Names files after what the catalog knows about them.

use std::collections::HashMap;

use super::layout::{self, LayoutFields};
use crate::config::LocalVolumeConfig;
use crate::error::{DsotError, Result};
use crate::model::{Artist, AudioAsset, EntityId, LocalFile, Recording};
use crate::storage::{LibraryService, Placement};

pub(super) fn render(
    volume: &str,
    config: &LocalVolumeConfig,
    fields: &LayoutFields,
) -> Result<String> {
    layout::render(&config.layout, fields).map_err(|message| DsotError::Backend {
        name: volume.to_string(),
        message,
    })
}

pub(super) fn recording_of(
    library: &LibraryService<'_>,
    asset: &AudioAsset,
) -> Result<Option<Recording>> {
    let recording = asset.recording_id.map(|id| library.get(id));
    Ok(recording.transpose()?.flatten())
}

/// Name an asset after the first release it is on.
pub(super) fn fields_of(library: &LibraryService<'_>, asset: &AudioAsset) -> Result<LayoutFields> {
    let Some(recording) = recording_of(library, asset)? else {
        return Ok(LayoutFields {
            disc: 1,
            ext: asset.codec.file_extension().to_string(),
            ..Default::default()
        });
    };
    let placements = library.placements_of(recording.id)?;
    fields(library, asset, &recording, placements.first())
}

/// Name an asset after a recording, as it is placed on a release.
pub(super) fn fields(
    library: &LibraryService<'_>,
    asset: &AudioAsset,
    recording: &Recording,
    placement: Option<&Placement>,
) -> Result<LayoutFields> {
    let name = |id: Option<EntityId>| -> Result<Option<String>> {
        let artist = id.map(|id| library.get::<Artist>(id)).transpose()?;
        Ok(artist.flatten().map(|artist| artist.name))
    };
    let by = name(recording.artist_id)?;
    let ext = asset.codec.file_extension().to_string();
    let Some(Placement {
        track,
        release,
        group,
    }) = placement
    else {
        return Ok(LayoutFields {
            artist: by,
            disc: 1,
            title: Some(recording.title.clone()),
            ext,
            ..Default::default()
        });
    };
    let discs = library.tracks_of(release.id)?;
    let album_artist = name(Some(group.artist_id))?.or(by);
    Ok(LayoutFields {
        // Keeps an album in one folder whoever plays on it.
        artist: album_artist.clone(),
        album_artist,
        album: Some(group.title.clone()),
        release_date: release.release_date.clone(),
        disc: track.disc_number,
        disc_count: discs.iter().map(|t| t.disc_number).max().unwrap_or(0),
        track: track.position,
        title: Some(track.title.clone()),
        ext,
    })
}

/// The release a file belongs to. A recording can be on several, for example
/// an album and a compilation; then the one that most files of the same folder
/// are on is meant.
pub(super) fn placement_of_file(
    library: &LibraryService<'_>,
    file: &LocalFile,
    recording: &Recording,
) -> Result<Option<Placement>> {
    let mut placements = library.placements_of(recording.id)?;
    if placements.len() < 2 {
        return Ok(placements.pop());
    }
    let mut votes: HashMap<EntityId, usize> = HashMap::new();
    let folder = file.rel_path.rsplit_once('/').map_or("", |(dir, _)| dir);
    for neighbour in library.local_files_in_folder(&file.volume_name, folder)? {
        let asset = library.find_asset_by_blake3(&neighbour.blake3)?;
        let Some(id) = asset.and_then(|asset| asset.recording_id) else {
            continue;
        };
        for track in library.tracks_with(id)? {
            *votes.entry(track.release_id).or_default() += 1;
        }
    }
    let votes = |p: &Placement| votes.get(&p.release.id).copied().unwrap_or(0);
    placements.reverse(); // `max_by_key` returns the last one of a tie
    Ok(placements.into_iter().max_by_key(votes))
}
