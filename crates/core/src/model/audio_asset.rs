use serde::{Deserialize, Serialize};

use super::EntityId;

lossless_enum! {
    /// Audio encoding of an asset.
    AudioCodec {
        Flac = "flac",
        Mp3 = "mp3",
        Opus = "opus",
        Aac = "aac",
        OggVorbis = "ogg_vorbis",
        Wav = "wav",
        Alac = "alac",
    }
}

/// `Custom` codec of AAC files without an MP4 container.
pub(crate) const RAW_AAC: &str = "aac_adts";

impl AudioCodec {
    /// Usual file extension, without the dot.
    pub fn file_extension(&self) -> &str {
        match self {
            Self::Aac | Self::Alac => "m4a",
            Self::OggVorbis => "ogg",
            Self::Custom(name) if name == RAW_AAC => "aac",
            other => other.as_str(),
        }
    }

    pub const fn is_lossless(&self) -> bool {
        matches!(self, Self::Flac | Self::Wav | Self::Alac)
    }
}

/// One encoded audio file, identified by its content wherever copies of it are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioAsset {
    pub id: EntityId,
    /// BLAKE3 hash of the whole file, as 64 lowercase hexadecimal digits.
    pub blake3: String,
    pub recording_id: Option<EntityId>,
    pub codec: AudioCodec,
    pub bitrate_kbps: Option<u32>,
    pub sample_rate_hz: Option<u32>,
    pub channels: Option<u16>,
    pub duration_ms: Option<u64>,
    pub byte_size: u64,
    #[serde(default)]
    pub deleted: bool,
}

impl AudioAsset {
    pub fn new(blake3: impl Into<String>, codec: AudioCodec, byte_size: u64) -> Self {
        Self {
            id: EntityId::new(),
            blake3: blake3.into(),
            recording_id: None,
            codec,
            bitrate_kbps: None,
            sample_rate_hz: None,
            channels: None,
            duration_ms: None,
            byte_size,
            deleted: false,
        }
    }
}
