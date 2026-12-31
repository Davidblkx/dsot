//! What is played and how far, the same for every user interface.
//!
//! The sound itself is made by the platform. Only programs that have no better
//! way use the `AudioEngine`, which needs the `audio` feature.

mod describe;
#[cfg(feature = "audio")]
mod engine;

use std::path::PathBuf;

use serde::Serialize;

use crate::model::EntityId;

#[cfg(feature = "audio")]
pub use engine::AudioEngine;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaybackStatus {
    /// Nothing was played yet.
    #[default]
    Idle,
    /// The file comes from another device or the cloud.
    Fetching,
    Playing,
    Paused,
    /// By the user, or because the track is over.
    Stopped,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlaybackTrack {
    pub asset_id: EntityId,
    /// Missing while nobody knows what the file is.
    pub recording_id: Option<EntityId>,
    pub title: String,
    pub artist: Option<String>,
    pub release_id: Option<EntityId>,
    pub release_title: Option<String>,
    pub codec: String,
    pub mime_type: String,
    pub duration_ms: Option<u64>,
    pub byte_size: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlaybackSnapshot {
    pub status: PlaybackStatus,
    /// Stays after the end, so that it can be played again.
    pub track: Option<PlaybackTrack>,
    pub position_ms: u64,
    pub duration_ms: Option<u64>,
    /// From 0 to 1. Keeps its value while muted.
    pub volume: f32,
    pub muted: bool,
    pub error: Option<String>,
}

impl Default for PlaybackSnapshot {
    fn default() -> Self {
        Self {
            status: PlaybackStatus::Idle,
            track: None,
            position_ms: 0,
            duration_ms: None,
            volume: 1.0,
            muted: false,
            error: None,
        }
    }
}

/// A track with a file on this device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedTrack {
    pub track: PlaybackTrack,
    pub path: PathBuf,
    /// `false` if this device already had a copy.
    pub downloaded: bool,
}

/// By name of the codec or usual file extension.
pub fn mime_type_for_codec(codec: &str) -> &'static str {
    match codec.to_ascii_lowercase().as_str() {
        "flac" => "audio/flac",
        "mp3" => "audio/mpeg",
        "opus" | "ogg" | "vorbis" | "ogg_vorbis" => "audio/ogg",
        // Those are in an MP4 container, unlike raw AAC.
        "m4a" | "aac" | "alac" | "mp4" => "audio/mp4",
        crate::model::RAW_AAC => "audio/aac",
        "wav" => "audio/wav",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::AudioCodec;

    #[test]
    fn every_codec_has_a_mime_type() {
        for (codec, expected) in [
            (AudioCodec::Flac, "audio/flac"),
            (AudioCodec::Mp3, "audio/mpeg"),
            (AudioCodec::Opus, "audio/ogg"),
            (AudioCodec::Aac, "audio/mp4"),
            (AudioCodec::OggVorbis, "audio/ogg"),
            (AudioCodec::Wav, "audio/wav"),
            (AudioCodec::Alac, "audio/mp4"),
            (AudioCodec::Custom("aac_adts".into()), "audio/aac"),
            (AudioCodec::Custom("ape".into()), "application/octet-stream"),
        ] {
            assert_eq!(mime_type_for_codec(codec.as_str()), expected, "{codec:?}");
        }
        for name in ["ogg", "vorbis"] {
            assert_eq!(mime_type_for_codec(name), "audio/ogg");
        }
        for name in ["m4a", "mp4", "M4A"] {
            assert_eq!(mime_type_for_codec(name), "audio/mp4");
        }
    }

    #[test]
    fn snapshots_are_readable_for_user_interfaces() {
        let json = serde_json::to_value(PlaybackSnapshot::default()).unwrap();
        assert_eq!(json["status"], "idle");
        assert_eq!(json["volume"], 1.0);
        assert!(json["track"].is_null());
    }
}
