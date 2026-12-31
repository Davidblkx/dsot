use super::{PlaybackTrack, mime_type_for_codec};
use crate::error::Result;
use crate::model::{Artist, AudioAsset, Recording};
use crate::storage::LibraryService;

impl PlaybackTrack {
    /// What the library knows about a file.
    pub fn describe(library: &LibraryService<'_>, asset: AudioAsset) -> Result<Self> {
        let recording: Option<Recording> = match asset.recording_id {
            Some(id) => library.get(id)?,
            None => None,
        };
        let placement = match &recording {
            Some(recording) => library.placements_of(recording.id)?.into_iter().next(),
            None => None,
        };
        let own_artist = recording.as_ref().and_then(|recording| recording.artist_id);
        let artist_id = own_artist.or_else(|| placement.as_ref().map(|p| p.group.artist_id));
        let artist: Option<Artist> = match artist_id {
            Some(id) => library.get(id)?,
            None => None,
        };
        let title = match &recording {
            Some(recording) => recording.title.clone(),
            None => file_name(library, &asset)?,
        };
        let duration = recording.as_ref().and_then(|r| r.duration_ms);
        let codec = asset.codec.as_str();
        Ok(Self {
            asset_id: asset.id,
            recording_id: recording.map(|recording| recording.id),
            title,
            artist: artist.map(|artist| artist.name),
            release_id: placement.as_ref().map(|p| p.release.id),
            release_title: placement.map(|p| p.release.title),
            mime_type: mime_type_for_codec(codec).to_string(),
            codec: codec.to_string(),
            duration_ms: asset.duration_ms.or(duration),
            byte_size: asset.byte_size,
        })
    }
}

/// The best name for a file nobody knows.
fn file_name(library: &LibraryService<'_>, asset: &AudioAsset) -> Result<String> {
    let files = library.local_files_by_blake3(&asset.blake3)?;
    let path = files.first().map(|file| file.rel_path.as_str());
    let name = path.and_then(|path| path.rsplit('/').next());
    Ok(name.unwrap_or("Unknown track").to_string())
}
