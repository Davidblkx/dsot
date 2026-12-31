//! Where the sound goes, and where it comes from.

use std::fs::File;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use rodio::mixer::Mixer;
use rodio::{CpalError, CpalErrorKind, Decoder, DeviceSinkBuilder, MixerDeviceSink, Source};

use super::opus::OpusSource;
use crate::error::{DsotError, Result};
use crate::model::AudioCodec;
use crate::playback::PlaybackTrack;

/// Tests have one that needs no device.
pub(super) type OpenOutput = Box<dyn Fn() -> Result<Output> + Send>;

/// An open audio device. Released when dropped.
pub(super) struct Output {
    pub(super) mixer: Mixer,
    pub(super) failure: Failure,
    _device: Option<MixerDeviceSink>,
}

/// Why the device stopped working, if it did.
#[derive(Clone, Default)]
pub(super) struct Failure(Arc<Mutex<Option<String>>>);

impl Failure {
    pub(super) fn report(&self, problem: String) {
        let mut failure = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        failure.get_or_insert(problem);
    }

    pub(super) fn get(&self) -> Option<String> {
        let failure = self.0.lock();
        failure.unwrap_or_else(PoisonError::into_inner).clone()
    }
}

pub(super) fn open_device() -> Result<Output> {
    let failure = Failure::default();
    let reported = failure.clone();
    let on_error = move |error: CpalError| {
        log::warn!("audio device: {error}");
        if ends_playback(error.kind()) {
            reported.report(format!("the audio device stopped working: {error}"));
        }
    };
    let unusable = |error| DsotError::Playback(format!("no audio device can be used: {error}"));
    let mut device = DeviceSinkBuilder::from_default_device()
        .map_err(unusable)?
        .with_error_callback(on_error)
        .open_sink_or_fallback()
        .map_err(unusable)?;
    device.log_on_drop(false);
    Ok(Output {
        mixer: device.mixer().clone(),
        failure,
        _device: Some(device),
    })
}

/// Others are only a short interruption, or none at all.
const fn ends_playback(kind: CpalErrorKind) -> bool {
    matches!(
        kind,
        CpalErrorKind::DeviceNotAvailable
            | CpalErrorKind::HostUnavailable
            | CpalErrorKind::StreamInvalidated
    )
}

pub(super) type AnySource = Box<dyn Source + Send>;

pub(super) fn open_file(track: &PlaybackTrack, path: &Path) -> Result<AnySource> {
    if track.codec == AudioCodec::Opus.as_str() {
        return Ok(Box::new(OpusSource::open(path)?));
    }
    let file = File::open(path).map_err(DsotError::io(path))?;
    match Decoder::try_from(file) {
        Ok(decoder) => Ok(Box::new(decoder)),
        Err(error) => Err(DsotError::Playback(format!(
            "cannot play this {} file: {error}",
            track.codec
        ))),
    }
}

#[cfg(test)]
impl Output {
    /// One that whoever has the other end of the mixer listens to.
    pub(super) fn without_device(mixer: Mixer, failure: Failure) -> Self {
        Self {
            mixer,
            failure,
            _device: None,
        }
    }
}
