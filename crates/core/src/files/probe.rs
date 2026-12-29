//! Reads audio properties, tags and the content hash of a file.

use std::fs::File;
use std::io::{BufReader, Seek};
use std::path::Path;

use lofty::config::ParseOptions;
use lofty::file::{AudioFile, FileType, TaggedFileExt};
use lofty::mp4::{Mp4Codec, Mp4File};
use lofty::probe::Probe;
use lofty::tag::{Accessor, ItemKey, Tag};

use super::hash::hash_file;
use crate::error::{DsotError, Result};
use crate::model::{AudioAsset, AudioCodec, Mbid, RAW_AAC};

/// Catalog information embedded in a file. Empty values count as missing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AudioTags {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub track: Option<u32>,
    pub disc: Option<u32>,
    pub isrc: Option<String>,
    pub recording_mbid: Option<Mbid>,
    pub release_mbid: Option<Mbid>,
    pub release_group_mbid: Option<Mbid>,
    pub artist_mbid: Option<Mbid>,
    pub album_artist_mbid: Option<Mbid>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioProbe {
    /// Not linked to a recording yet.
    pub asset: AudioAsset,
    pub tags: AudioTags,
}

impl AudioProbe {
    /// Read a file without ever holding all of it in memory.
    pub fn read(path: &Path) -> Result<Self> {
        let invalid = |error: &dyn std::fmt::Display| DsotError::InvalidAudio(error.to_string());
        let options = ParseOptions::new().read_cover_art(false);
        let file = File::open(path).map_err(DsotError::io(path))?;
        let byte_size = file.metadata().map_err(DsotError::io(path))?.len();
        let mut reader = BufReader::new(file);
        let mut probe = Probe::new(&mut reader).options(options);
        if let Some(file_type) = FileType::from_path(path) {
            probe = probe.set_file_type(file_type);
        }
        // The content decides; the extension is only a fallback.
        let probe = probe.guess_file_type().map_err(DsotError::io(path))?;
        let file_type = probe.file_type();
        let tagged = probe.read().map_err(|error| invalid(&error))?;

        let codec = match file_type {
            Some(FileType::Mp4) => {
                reader.rewind().map_err(DsotError::io(path))?;
                let mp4 =
                    Mp4File::read_from(&mut reader, options).map_err(|error| invalid(&error))?;
                mp4_codec(mp4.properties().codec())
            }
            other => codec(other),
        };
        let properties = tagged.properties();
        let duration = u64::try_from(properties.duration().as_millis()).ok();
        let bitrate = properties
            .audio_bitrate()
            .or_else(|| properties.overall_bitrate());
        let asset = AudioAsset {
            bitrate_kbps: bitrate.filter(|n| *n > 0),
            sample_rate_hz: properties.sample_rate().filter(|n| *n > 0),
            channels: properties.channels().map(u16::from).filter(|n| *n > 0),
            duration_ms: duration.filter(|n| *n > 0),
            ..AudioAsset::new(hash_file(path)?, codec, byte_size)
        };
        let primary = tagged.primary_tag();
        let tags: Vec<_> = primary.into_iter().chain(tagged.tags()).collect();
        Ok(Self {
            asset,
            tags: read_tags(&tags),
        })
    }
}

fn codec(file_type: Option<FileType>) -> AudioCodec {
    match file_type {
        Some(FileType::Flac) => AudioCodec::Flac,
        Some(FileType::Mpeg) => AudioCodec::Mp3,
        Some(FileType::Opus) => AudioCodec::Opus,
        Some(FileType::Aac) => AudioCodec::Custom(RAW_AAC.to_string()),
        Some(FileType::Vorbis) => AudioCodec::OggVorbis,
        Some(FileType::Wav) => AudioCodec::Wav,
        Some(other) => AudioCodec::Custom(format!("{other:?}").to_lowercase()),
        None => AudioCodec::Custom("unknown".to_string()),
    }
}

fn mp4_codec(codec: Option<Mp4Codec>) -> AudioCodec {
    match codec {
        Some(Mp4Codec::ALAC) => AudioCodec::Alac,
        Some(Mp4Codec::FLAC) => AudioCodec::Flac,
        Some(Mp4Codec::MP3) => AudioCodec::Mp3,
        _ => AudioCodec::Aac,
    }
}

/// Files can carry several kinds of tags; the first one with a value wins.
fn read_tags(tags: &[&Tag]) -> AudioTags {
    let text = |key: ItemKey| {
        let mut values = tags.iter().filter_map(|tag| tag.get_string(key));
        let value = values.find(|value| !value.trim().is_empty());
        value.map(|value| value.trim().to_string())
    };
    let mbid = |key: ItemKey| text(key)?.parse::<Mbid>().ok();
    AudioTags {
        title: text(ItemKey::TrackTitle),
        artist: text(ItemKey::TrackArtist),
        album: text(ItemKey::AlbumTitle),
        album_artist: text(ItemKey::AlbumArtist),
        track: tags.iter().find_map(|tag| tag.track()).filter(|n| *n > 0),
        disc: tags.iter().find_map(|tag| tag.disk()).filter(|n| *n > 0),
        isrc: text(ItemKey::Isrc),
        recording_mbid: mbid(ItemKey::MusicBrainzRecordingId),
        release_mbid: mbid(ItemKey::MusicBrainzReleaseId),
        release_group_mbid: mbid(ItemKey::MusicBrainzReleaseGroupId),
        artist_mbid: mbid(ItemKey::MusicBrainzArtistId),
        album_artist_mbid: mbid(ItemKey::MusicBrainzReleaseArtistId),
    }
}
