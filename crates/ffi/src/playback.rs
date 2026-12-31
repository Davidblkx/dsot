use std::sync::{Mutex, PoisonError};

use dsot_core::playback::{PlaybackTrack, PreparedTrack};
use dsot_core::progress::Progress;

use crate::app::{DsotApp, parse_id};
use crate::error::Result;

/// A track with a file on this device, ready for the player of the platform.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FfiPreparedTrack {
    pub asset_id: String,
    /// Missing while nobody knows what the file is.
    pub recording_id: Option<String>,
    pub title: String,
    pub artist: Option<String>,
    pub release_id: Option<String>,
    pub release_title: Option<String>,
    pub codec: String,
    pub mime_type: String,
    pub path: String,
    pub duration_ms: Option<u64>,
    pub byte_size: u64,
}

impl From<PreparedTrack> for FfiPreparedTrack {
    fn from(PreparedTrack { track, path, .. }: PreparedTrack) -> Self {
        let PlaybackTrack {
            asset_id,
            recording_id,
            release_id,
            ..
        } = track;
        Self {
            asset_id: asset_id.to_string(),
            recording_id: recording_id.map(|id| id.to_string()),
            title: track.title,
            artist: track.artist,
            release_id: release_id.map(|id| id.to_string()),
            release_title: track.release_title,
            codec: track.codec,
            mime_type: track.mime_type,
            path: path.display().to_string(),
            duration_ms: track.duration_ms,
            byte_size: track.byte_size,
        }
    }
}

/// The track that is made ready. Only the last one matters.
#[derive(Default)]
pub(crate) struct Preparing(Mutex<Progress>);

impl Preparing {
    /// Give up the last one for the next one.
    fn restart(&self) -> Progress {
        let mut current = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        current.cancel();
        *current = Progress::default();
        current.clone()
    }
}

#[uniffi::export]
impl DsotApp {
    /// Get the file of an asset, from another device or the cloud if needed.
    /// Cancels the one that is prepared at the moment.
    pub fn prepare_playback(&self, asset_id: String) -> Result<FfiPreparedTrack> {
        let id = parse_id(&asset_id)?;
        let progress = self.preparing.restart();
        self.run(self.app.prepare_playback_watched(id, &progress))
            .map(Into::into)
    }

    /// Like `prepare_playback` for the best available file of a recording.
    pub fn prepare_recording_playback(&self, recording_id: String) -> Result<FfiPreparedTrack> {
        let id = parse_id(&recording_id)?;
        let progress = self.preparing.restart();
        self.run(self.app.prepare_recording_playback_watched(id, &progress))
            .map(Into::into)
    }

    /// Stop downloading a track nobody waits for any more.
    pub fn cancel_playback_preparation(&self) {
        self.preparing.restart();
    }
}
