//! Makes sure that there is a file to play.

use super::App;
use crate::error::{DsotError, Result};
use crate::model::{AudioAsset, EntityId, Recording};
use crate::playback::{PlaybackTrack, PreparedTrack};
use crate::progress::Progress;

impl App {
    /// Get the file of an asset, from another device or the cloud if this one
    /// does not have it.
    pub async fn prepare_playback(&self, asset_id: EntityId) -> Result<PreparedTrack> {
        self.prepare_playback_watched(asset_id, &Progress::default())
            .await
    }

    /// Get the best file of a recording that is available.
    pub async fn prepare_recording_playback(
        &self,
        recording_id: EntityId,
    ) -> Result<PreparedTrack> {
        self.prepare_recording_playback_watched(recording_id, &Progress::default())
            .await
    }

    /// Like [`Self::prepare_playback`]. Cancelling it ends a download.
    pub async fn prepare_playback_watched(
        &self,
        asset_id: EntityId,
        progress: &Progress,
    ) -> Result<PreparedTrack> {
        let track = self.playback_track(asset_id).await?;
        let fetched = tokio::select! {
            // Else a file that is here could still win.
            biased;
            () = progress.cancelled() => return Err(cancelled()),
            fetched = self.fetch_file(asset_id) => fetched?,
        };
        Ok(PreparedTrack {
            track,
            path: fetched.path,
            downloaded: fetched.downloaded,
        })
    }

    /// Like [`Self::prepare_recording_playback`]. Cancelling it ends a download.
    pub async fn prepare_recording_playback_watched(
        &self,
        recording_id: EntityId,
        progress: &Progress,
    ) -> Result<PreparedTrack> {
        let (title, assets) = self
            .library(move |library| {
                let recording: Recording = library.require(recording_id)?;
                Ok((recording.title, library.playable_assets_of(recording_id)?))
            })
            .await?;
        let mut failure = None;
        for asset in assets {
            match self.prepare_playback_watched(asset.id, progress).await {
                Err(error) if !progress.is_cancelled() => {
                    failure.get_or_insert(error);
                }
                result => return result,
            }
        }
        Err(failure.unwrap_or_else(|| {
            DsotError::Playback(format!("there is no audio file of \"{title}\""))
        }))
    }

    /// What there is to know about a file, without getting it.
    pub async fn playback_track(&self, asset_id: EntityId) -> Result<PlaybackTrack> {
        self.library(move |library| {
            let asset: AudioAsset = library.require(asset_id)?;
            PlaybackTrack::describe(library, asset)
        })
        .await
    }
}

fn cancelled() -> DsotError {
    DsotError::Aborted("it was cancelled".to_string())
}

#[cfg(test)]
mod tests;
