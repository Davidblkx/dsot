//! Plays one file at a time on the default audio device.

mod opus;
mod output;
mod worker;

use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

use super::{PlaybackSnapshot, PlaybackTrack};
use crate::error::{DsotError, Result};
use output::OpenOutput;
use worker::{Action, Request, Worker};

/// Can be shared between threads, although audio devices often cannot: a
/// thread of its own has the device. It is only opened to play something, so
/// this also works on computers without one.
///
/// All methods wait until the change is made, which can take a moment.
#[derive(Debug)]
pub struct AudioEngine {
    /// Only taken when dropped, which ends the thread.
    requests: Option<Sender<Request>>,
    worker: Option<JoinHandle<()>>,
    state: SharedState,
}

#[derive(Debug, Clone, Default)]
struct SharedState(Arc<Mutex<PlaybackSnapshot>>);

impl SharedState {
    fn lock(&self) -> MutexGuard<'_, PlaybackSnapshot> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioEngine {
    pub fn new() -> Self {
        Self::with_output(Box::new(output::open_device))
    }

    fn with_output(open: OpenOutput) -> Self {
        let (requests, receiver) = mpsc::channel();
        let state = SharedState::default();
        let worker = Worker::new(open, state.clone());
        let thread = std::thread::Builder::new().name("audio".to_string());
        // Without a thread, every request reports that.
        let worker = thread.spawn(move || worker.run(&receiver)).ok();
        Self {
            requests: Some(requests),
            worker,
            state,
        }
    }

    /// Play from the start, instead of what is playing now.
    pub fn play(&self, track: PlaybackTrack, path: PathBuf) -> Result<PlaybackSnapshot> {
        self.request(Action::Play(Box::new(track), path))
    }

    /// Does nothing if nothing is playing.
    pub fn pause(&self) -> Result<PlaybackSnapshot> {
        self.request(Action::Pause)
    }

    /// Does nothing if nothing is paused.
    pub fn resume(&self) -> Result<PlaybackSnapshot> {
        self.request(Action::Resume)
    }

    pub fn stop(&self) -> Result<PlaybackSnapshot> {
        self.request(Action::Stop)
    }

    /// Fails if nothing is playing or paused.
    pub fn seek(&self, position_ms: u64) -> Result<PlaybackSnapshot> {
        self.request(Action::Seek(position_ms))
    }

    /// Values below 0 or above 1 become the nearest possible one.
    pub fn set_volume(&self, volume: f32) -> Result<PlaybackSnapshot> {
        if volume.is_nan() {
            return Err(DsotError::InvalidInput(
                "the volume is not a number".to_string(),
            ));
        }
        self.request(Action::Volume(volume.clamp(0.0, 1.0)))
    }

    pub fn set_muted(&self, muted: bool) -> Result<PlaybackSnapshot> {
        self.request(Action::Muted(muted))
    }

    /// Never waits.
    pub fn snapshot(&self) -> PlaybackSnapshot {
        self.state.lock().clone()
    }

    fn request(&self, action: Action) -> Result<PlaybackSnapshot> {
        let gone = || DsotError::Playback("the audio thread is not running".to_string());
        let (reply, answer) = mpsc::channel();
        let requests = self.requests.as_ref().ok_or_else(gone)?;
        let request = Request { action, reply };
        requests.send(request).map_err(|_| gone())?;
        answer.recv().map_err(|_| gone())??;
        Ok(self.snapshot())
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        drop(self.requests.take());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests;
