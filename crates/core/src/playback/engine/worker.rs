//! The thread that has the audio device.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use rodio::Player;

use super::SharedState;
use super::output::{OpenOutput, Output, open_file};
use crate::error::{DsotError, Result};
use crate::playback::{PlaybackSnapshot, PlaybackStatus, PlaybackTrack};

/// How often the position is updated.
const TICK: Duration = Duration::from_millis(50);
/// How long the device stays open for the next track. Also lets it play what
/// it already has of the last one.
const RELEASE_AFTER: Duration = Duration::from_secs(5);
/// A device that works needs a fraction of that.
const SEEK_TIMEOUT: Duration = Duration::from_secs(5);

pub(super) struct Request {
    pub(super) action: Action,
    pub(super) reply: Sender<Result<()>>,
}

pub(super) enum Action {
    Play(Box<PlaybackTrack>, PathBuf),
    Pause,
    Resume,
    Stop,
    Seek(u64),
    Volume(f32),
    Muted(bool),
}

pub(super) struct Worker {
    open: OpenOutput,
    state: SharedState,
}

/// What is only known to the thread, as devices cannot be moved to others.
#[derive(Default)]
struct Session {
    // Dropped before the device it plays on.
    player: Option<Arc<Player>>,
    output: Option<Output>,
}

impl Worker {
    pub(super) fn new(open: OpenOutput, state: SharedState) -> Self {
        Self { open, state }
    }

    /// Until the engine is dropped.
    pub(super) fn run(self, requests: &Receiver<Request>) {
        let mut session = Session::default();
        loop {
            let wait = match &session {
                Session {
                    player: Some(_), ..
                } => TICK,
                _ => RELEASE_AFTER,
            };
            match requests.recv_timeout(wait) {
                Ok(Request { action, reply }) => {
                    let result = self.perform(action, &mut session);
                    self.update(&mut session);
                    let _ = reply.send(result); // the asker may be gone
                }
                Err(RecvTimeoutError::Timeout) if session.player.is_some() => {
                    self.update(&mut session);
                }
                Err(RecvTimeoutError::Timeout) => session.output = None,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn perform(&self, action: Action, session: &mut Session) -> Result<()> {
        match action {
            Action::Play(track, path) => {
                let result = self.play(*track, &path, session);
                if let Err(error) = &result {
                    self.fail(session, error.to_string());
                }
                return result;
            }
            Action::Pause => {
                if let Some(player) = &session.player {
                    player.pause();
                    self.state.lock().status = PlaybackStatus::Paused;
                }
            }
            Action::Resume => {
                if let Some(player) = &session.player {
                    player.play();
                    self.state.lock().status = PlaybackStatus::Playing;
                }
            }
            Action::Stop => self.stop(session),
            Action::Seek(position_ms) => return self.seek(position_ms, session),
            Action::Volume(volume) => {
                self.state.lock().volume = volume;
                self.apply_volume(session);
            }
            Action::Muted(muted) => {
                self.state.lock().muted = muted;
                self.apply_volume(session);
            }
        }
        Ok(())
    }

    fn play(&self, track: PlaybackTrack, path: &Path, session: &mut Session) -> Result<()> {
        session.silence();
        let source = open_file(&track, path);
        {
            let mut state = self.state.lock();
            let decoded = source.as_ref().ok().and_then(|s| s.total_duration());
            state.duration_ms = decoded.map(millis).or(track.duration_ms);
            state.position_ms = 0;
            state.track = Some(track);
        }
        let source = source?;
        if session.output.as_ref().is_some_and(Output::is_broken) {
            session.output = None;
        }
        let output = match session.output.take() {
            Some(output) => output,
            None => (self.open)()?,
        };
        let player = Player::connect_new(&output.mixer);
        player.set_volume(loudness(&self.state.lock()));
        player.append(source);
        session.output = Some(output);
        session.player = Some(Arc::new(player));
        let mut state = self.state.lock();
        state.status = PlaybackStatus::Playing;
        state.error = None;
        Ok(())
    }

    fn stop(&self, session: &mut Session) {
        session.silence();
        let mut state = self.state.lock();
        state.position_ms = 0;
        state.error = None;
        if state.status != PlaybackStatus::Idle {
            state.status = PlaybackStatus::Stopped;
        }
    }

    fn seek(&self, position_ms: u64, session: &Session) -> Result<()> {
        let Some(player) = session.player.clone() else {
            return Err(DsotError::Playback("nothing is playing".to_string()));
        };
        let duration = self.state.lock().duration_ms;
        let position_ms = duration.map_or(position_ms, |duration| position_ms.min(duration));
        // It waits for the device, forever if that is gone.
        let (done, result) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = done.send(player.try_seek(Duration::from_millis(position_ms)));
        });
        match result.recv_timeout(SEEK_TIMEOUT) {
            Ok(Ok(())) => Ok(()),
            Ok(Err(error)) => Err(DsotError::Playback(format!(
                "cannot jump to another position of this file: {error}"
            ))),
            Err(_) => Err(DsotError::Playback(
                "the audio device does not respond".to_string(),
            )),
        }
    }

    fn apply_volume(&self, session: &Session) {
        if let Some(player) = &session.player {
            player.set_volume(loudness(&self.state.lock()));
        }
    }

    /// Follow what happened since the last time.
    fn update(&self, session: &mut Session) {
        let Some(player) = &session.player else {
            return;
        };
        if let Some(problem) = session.output.as_ref().and_then(|o| o.failure.get()) {
            self.fail(session, problem);
        } else if player.empty() {
            self.stop(session);
        } else {
            let position = millis(player.get_pos());
            let mut state = self.state.lock();
            state.position_ms = state.duration_ms.map_or(position, |end| position.min(end));
        }
    }

    fn fail(&self, session: &mut Session, problem: String) {
        session.silence();
        let mut state = self.state.lock();
        state.status = PlaybackStatus::Error;
        state.position_ms = 0;
        state.error = Some(problem);
    }
}

impl Session {
    fn silence(&mut self) {
        if let Some(player) = self.player.take() {
            player.stop();
        }
    }
}

impl Output {
    fn is_broken(&self) -> bool {
        self.failure.get().is_some()
    }
}

const fn loudness(state: &PlaybackSnapshot) -> f32 {
    if state.muted { 0.0 } else { state.volume }
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}
