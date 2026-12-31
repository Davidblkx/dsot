//! Writes what the catalog knows into audio files. Only on request, as it
//! changes the content hash that identifies a file.

mod asset;
mod record;

use std::fs::{self, File};
use std::io::{BufReader, Seek};
use std::path::Path;

use lofty::config::{ParseOptions, WriteOptions};
use lofty::error::FileEncodingError;
use lofty::file::TaggedFileExt;
use lofty::id3::v2::{Frame, Id3v2Tag};
use lofty::tag::{ItemKey, Tag, TagExt, TagType};

pub use asset::{
    TagWriteOptions, TagWriteReport, TagWriteStatus, TagWriteSummary, write_asset_tags,
    write_release_tags, write_volume_tags, write_volume_tags_watched,
};

use super::placing::Staged;
use super::{hash, probe};
use crate::error::{DsotError, Result};
use crate::model::{Artist, Mbid, Recording};
use crate::permissions::allow_permission_refusal;
use crate::storage::{LibraryService, Placement};

/// Everything DSOT writes into a file. Missing values leave what is there.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CanonicalTags {
    pub title: Option<String>,
    pub artist: Option<String>,
    /// Only written if the file names no artist at all.
    pub fallback_artist: Option<String>,
    pub album_artist: Option<String>,
    pub album: Option<String>,
    pub track_number: Option<u32>,
    /// Tracks on the same disc.
    pub track_total: Option<u32>,
    pub disc_number: Option<u32>,
    pub disc_total: Option<u32>,
    pub release_date: Option<String>,
    pub isrc: Option<String>,
    pub barcode: Option<String>,
    pub label: Option<String>,
    pub recording_mbid: Option<Mbid>,
    pub track_mbid: Option<Mbid>,
    pub release_mbid: Option<Mbid>,
    pub release_group_mbid: Option<Mbid>,
    pub artist_mbid: Option<Mbid>,
    pub album_artist_mbid: Option<Mbid>,
}

impl CanonicalTags {
    pub(super) fn from_catalog(
        library: &LibraryService<'_>,
        recording: &Recording,
        placement: Option<&Placement>,
    ) -> Result<Self> {
        let by = recording.artist_id.map(|id| library.get::<Artist>(id));
        let by = by.transpose()?.flatten();
        let mut tags = Self {
            title: Some(recording.title.clone()),
            artist: by.as_ref().map(|artist| artist.name.clone()),
            artist_mbid: by.and_then(|artist| artist.mbid),
            isrc: recording.isrc.clone(),
            recording_mbid: recording.mbid,
            ..Self::default()
        };
        let Some(Placement {
            track,
            release,
            group,
        }) = placement
        else {
            return Ok(tags);
        };
        let tracks = library.tracks_of(release.id)?;
        let on_disc = tracks.iter().filter(|t| t.disc_number == track.disc_number);
        let album_artist = library.get::<Artist>(group.artist_id)?;
        tags.title = Some(track.title.clone());
        tags.album = Some(release.title.clone());
        tags.track_number = Some(track.position);
        tags.track_total = u32::try_from(on_disc.count()).ok();
        tags.disc_number = Some(track.disc_number);
        tags.disc_total = tracks.iter().map(|t| t.disc_number).max();
        tags.release_date.clone_from(&release.release_date);
        tags.barcode.clone_from(&release.barcode);
        tags.label.clone_from(&release.label);
        tags.track_mbid = track.mbid;
        tags.release_mbid = release.mbid;
        tags.release_group_mbid = group.mbid;
        if let Some(artist) = album_artist {
            tags.fallback_artist = Some(artist.name.clone());
            tags.album_artist = Some(artist.name);
            tags.album_artist_mbid = artist.mbid;
        }
        Ok(tags)
    }

    fn items(&self) -> Vec<(ItemKey, String)> {
        let text = |value: &Option<String>| value.clone().filter(|v| !v.trim().is_empty());
        let number = |value: Option<u32>| value.filter(|n| *n > 0).map(|n| n.to_string());
        let mbid = |value: Option<Mbid>| value.map(|id| id.to_string());
        [
            (ItemKey::TrackTitle, text(&self.title)),
            (ItemKey::TrackArtist, text(&self.artist)),
            (ItemKey::AlbumArtist, text(&self.album_artist)),
            (ItemKey::AlbumTitle, text(&self.album)),
            (ItemKey::TrackNumber, number(self.track_number)),
            (ItemKey::TrackTotal, number(self.track_total)),
            (ItemKey::DiscNumber, number(self.disc_number)),
            (ItemKey::DiscTotal, number(self.disc_total)),
            (ItemKey::RecordingDate, text(&self.release_date)),
            (ItemKey::Isrc, text(&self.isrc)),
            (ItemKey::Barcode, text(&self.barcode)),
            (ItemKey::Label, text(&self.label)),
            (ItemKey::MusicBrainzRecordingId, mbid(self.recording_mbid)),
            (ItemKey::MusicBrainzTrackId, mbid(self.track_mbid)),
            (ItemKey::MusicBrainzReleaseId, mbid(self.release_mbid)),
            (
                ItemKey::MusicBrainzReleaseGroupId,
                mbid(self.release_group_mbid),
            ),
            (ItemKey::MusicBrainzArtistId, mbid(self.artist_mbid)),
            (
                ItemKey::MusicBrainzReleaseArtistId,
                mbid(self.album_artist_mbid),
            ),
        ]
        .into_iter()
        .filter_map(|(key, value)| Some((key, value?)))
        .collect()
    }

    /// Update a tag. Returns whether anything changed.
    fn apply(&self, tag: &mut Tag) -> bool {
        let mut changed = false;
        let mut items = self.items();
        if tag.get_string(ItemKey::TrackArtist).is_none() && self.artist.is_none() {
            let artist = self.fallback_artist.clone();
            items.extend(artist.map(|artist| (ItemKey::TrackArtist, artist)));
        }
        for (key, value) in items {
            // ID3v2 has one frame for both, read as the publisher.
            let is_shared = key == ItemKey::Label && tag.tag_type() == TagType::Id3v2;
            let key = if is_shared { ItemKey::Publisher } else { key };
            let mut present = tag.get_strings(key);
            if present.next() == Some(value.as_str()) && present.next().is_none() {
                continue;
            }
            drop(present);
            changed |= tag.insert_text(key, value);
        }
        changed
    }
}

/// Write tags into a file and return its new hash and size, or `None` if it
/// has them already. The file is replaced in one step; when anything fails it
/// is left as it was.
pub fn write_tags_to_file(path: &Path, tags: &CanonicalTags) -> Result<Option<(String, u64)>> {
    let before = hash::hash_file(path)?;
    write_verified(path, &before, tags)
}

/// Like [`write_tags_to_file`], for a file with known content.
fn write_verified(
    path: &Path,
    blake3: &str,
    tags: &CanonicalTags,
) -> Result<Option<(String, u64)>> {
    let folder = path.parent().unwrap_or(Path::new("."));
    let staged = Staged::copy(folder, path, blake3)?;
    let Some(after) = edit_tags(staged.path(), path, blake3, tags)? else {
        return Ok(None);
    };
    let permissions = fs::metadata(path).map_err(DsotError::io(path))?;
    let copied = fs::set_permissions(staged.path(), permissions.permissions());
    allow_permission_refusal(path, copied).map_err(DsotError::io(path))?;
    staged.replace(path)?;
    Ok(Some(after))
}

/// Change the tags of a file nobody else uses yet. `name` is a path with the
/// usual extension. Returns the new hash and size, or `None` if nothing changed.
pub(super) fn edit_tags(
    path: &Path,
    name: &Path,
    blake3: &str,
    tags: &CanonicalTags,
) -> Result<Option<(String, u64)>> {
    let mut reader = BufReader::new(File::open(path).map_err(DsotError::io(path))?);
    let mut tagged = probe::read_file(&mut reader, name, ParseOptions::new())?;
    drop(reader);
    let kind = tagged.primary_tag_type();
    let mut tag = tagged.remove(kind).unwrap_or_else(|| Tag::new(kind));
    if !tags.apply(&mut tag) {
        return Ok(None);
    }
    let failed = |error: FileEncodingError| DsotError::TagWrite {
        path: name.to_path_buf(),
        message: error.to_string(),
    };
    let mut file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .map_err(DsotError::io(path))?;
    let options = WriteOptions::default();
    if kind == TagType::Id3v2 {
        in_stable_order(tag.into()).save_to(&mut file, options)
    } else {
        tag.save_to(&mut file, options)
    }
    .map_err(failed)?;
    file.sync_all().map_err(DsotError::io(path))?;
    file.rewind().map_err(DsotError::io(path))?;
    drop(file);
    let after = hash::hash_file(path)?;
    let size = fs::metadata(path).map_err(DsotError::io(path))?.len();
    Ok((after != blake3).then_some((after, size)))
}

/// `lofty` returns converted frames in random order. The same tags must give
/// the same file, or importing something twice would store it twice.
fn in_stable_order(tag: Id3v2Tag) -> Id3v2Tag {
    let mut sorted = Id3v2Tag::new();
    sorted.set_flags(*tag.flags());
    let mut frames: Vec<_> = tag.into_iter().collect();
    frames.sort_by_cached_key(|frame| {
        let is_picture = matches!(frame, Frame::Picture(_));
        // Pictures are in order already, and too large to be printed.
        let content = (!is_picture).then(|| format!("{frame:?}"));
        (is_picture, content)
    });
    for frame in frames {
        sorted.insert(frame);
    }
    sorted
}
