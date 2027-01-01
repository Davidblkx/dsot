//! Gets the file of a track and plays it. The last wish of the user wins,
//! however long the others take.

mod queue;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use dsot_core::app::App;
use dsot_core::model::EntityId;
use dsot_core::playback::{
    AudioEngine, PlaybackSnapshot, PlaybackStatus, PlaybackTrack, PreparedTrack,
};
use dsot_core::progress::Progress;
use dsot_core::{DsotError, Result};
use serde::Serialize;

pub use queue::QueuePosition;

#[derive(Default)]
pub struct DesktopPlayback {
    engine: Arc<AudioEngine>,
    next: Mutex<Next>,
    /// Held while the engine starts or stops, so that both happen in order.
    switching: tokio::sync::Mutex<()>,
}

/// What the interface shows.
#[derive(Debug, Serialize)]
pub struct DesktopSnapshot {
    #[serde(flatten)]
    pub playback: PlaybackSnapshot,
    /// Missing if what plays is not from a queue.
    #[serde(flatten)]
    pub position: Option<QueuePosition>,
    /// Another track may follow by itself, also if this one stopped.
    pub continues: bool,
}

/// A track that is not with the engine, unlike the one that plays.
#[derive(Default)]
struct Next {
    /// Changes whenever the user wants something else.
    wish: u64,
    /// Where the wish is from. Stays once it plays.
    position: Option<QueuePosition>,
    /// Something waits for the end, to play the next item.
    continues: bool,
    /// Cancels getting the file.
    fetching: Option<Progress>,
    track: Option<PlaybackTrack>,
    /// Why there is no file.
    problem: Option<String>,
}

#[derive(Clone, Copy)]
pub enum Wanted {
    Asset(EntityId),
    /// The best file of it.
    Recording(EntityId),
}

impl DesktopPlayback {
    fn next(&self) -> MutexGuard<'_, Next> {
        self.next.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn snapshot(&self) -> DesktopSnapshot {
        let next = self.next();
        DesktopSnapshot {
            playback: self.playback(&next),
            position: next.position,
            continues: next.continues,
        }
    }

    fn playback(&self, next: &Next) -> PlaybackSnapshot {
        let engine = self.engine.snapshot();
        let status = match next {
            Next {
                fetching: Some(_), ..
            } => PlaybackStatus::Fetching,
            Next {
                problem: Some(_), ..
            } => PlaybackStatus::Error,
            _ => return engine,
        };
        PlaybackSnapshot {
            status,
            position_ms: 0,
            duration_ms: next.track.as_ref().and_then(|track| track.duration_ms),
            track: next.track.clone(),
            error: next.problem.clone(),
            ..engine
        }
    }

    /// Returns when it plays, failed or is not wanted any more.
    pub async fn play(&self, app: &App, wanted: Wanted) -> Result<DesktopSnapshot> {
        self.start(app, wanted, None).await?;
        Ok(self.snapshot())
    }

    /// Like [`Self::play`]. Returns the number of the wish.
    async fn start(
        &self,
        app: &App,
        wanted: Wanted,
        position: Option<QueuePosition>,
    ) -> Result<u64> {
        let progress = Progress::default();
        let wish = self.replace(Some(progress.clone()), position);
        self.silence().await?;
        let prepared = self.prepare(app, wanted, wish, &progress).await;

        let _switching = self.switching.lock().await;
        if self.next().wish != wish {
            return Ok(wish);
        }
        match prepared {
            Ok(PreparedTrack { track, path, .. }) => {
                // A failure is part of the state of the engine.
                let _ = self.ask(move |engine| engine.play(track, path)).await;
                self.update(wish, |next| {
                    (next.fetching, next.track) = (None, None);
                });
            }
            Err(error) => self.update(wish, |next| {
                next.fetching = None;
                next.problem = Some(error.to_string());
            }),
        }
        Ok(wish)
    }

    pub async fn stop(&self) -> Result<DesktopSnapshot> {
        self.replace(None, None);
        self.silence().await?;
        Ok(self.snapshot())
    }

    /// Anything that neither starts nor stops.
    pub async fn change(
        &self,
        action: impl FnOnce(&AudioEngine) -> Result<PlaybackSnapshot> + Send + 'static,
    ) -> Result<DesktopSnapshot> {
        self.ask(action).await?;
        Ok(self.snapshot())
    }

    async fn prepare(
        &self,
        app: &App,
        wanted: Wanted,
        wish: u64,
        progress: &Progress,
    ) -> Result<PreparedTrack> {
        let asset = match wanted {
            Wanted::Asset(id) => Some(id),
            Wanted::Recording(id) => app.recording(id).await?.playable_asset_id,
        };
        if let Some(asset) = asset {
            // Say what is coming while it is fetched.
            let track = app.playback_track(asset).await?;
            self.update(wish, |next| next.track = Some(track));
        }
        match wanted {
            Wanted::Asset(id) => app.prepare_playback_watched(id, progress).await,
            Wanted::Recording(id) => app.prepare_recording_playback_watched(id, progress).await,
        }
    }

    /// Forget the last wish.
    fn replace(&self, fetching: Option<Progress>, position: Option<QueuePosition>) -> u64 {
        let mut next = self.next();
        if let Some(progress) = &next.fetching {
            progress.cancel();
        }
        let wish = next.wish + 1;
        *next = Next {
            wish,
            position,
            continues: position.is_some(),
            fetching,
            ..Next::default()
        };
        wish
    }

    /// Unless the user wants something else by now.
    fn update(&self, wish: u64, change: impl FnOnce(&mut Next)) {
        let mut next = self.next();
        if next.wish == wish {
            change(&mut next);
        }
    }

    async fn silence(&self) -> Result<()> {
        let _switching = self.switching.lock().await;
        self.ask(AudioEngine::stop).await.map(drop)
    }

    /// The engine blocks until it is done.
    async fn ask(
        &self,
        action: impl FnOnce(&AudioEngine) -> Result<PlaybackSnapshot> + Send + 'static,
    ) -> Result<PlaybackSnapshot> {
        let engine = self.engine.clone();
        let done = tauri::async_runtime::spawn_blocking(move || action(&engine)).await;
        done.map_err(|error| DsotError::Aborted(error.to_string()))?
    }
}

#[cfg(test)]
mod tests;
