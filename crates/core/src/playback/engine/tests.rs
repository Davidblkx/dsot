//! No audio device is needed: a thread takes the sound, ten times faster than
//! a person would hear it.

use std::fs;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use tempfile::TempDir;

use self::files::{opus, wav};
use super::output::{Failure, Output, open_file};
use super::*;
use crate::model::EntityId;
use crate::playback::PlaybackStatus::{self, *};
use crate::playback::mime_type_for_codec;

mod files;

#[derive(Default)]
struct Heard {
    /// Bits of the loudest sample of the last moment.
    peak: AtomicU32,
    opened: AtomicUsize,
    failure: Failure,
}

impl Heard {
    fn peak(&self) -> f32 {
        f32::from_bits(self.peak.load(Ordering::SeqCst))
    }
}

struct Setup {
    dir: TempDir,
    engine: AudioEngine,
    heard: Arc<Heard>,
}

const STEREO: rodio::ChannelCount = rodio::ChannelCount::new(2).unwrap();
const RATE: rodio::SampleRate = rodio::SampleRate::new(48_000).unwrap();

fn fake_output(heard: &Arc<Heard>) -> Result<Output> {
    heard.opened.fetch_add(1, Ordering::SeqCst);
    let (mixer, mut sound) = rodio::mixer::mixer(STEREO, RATE);
    let listener = Arc::downgrade(heard);
    std::thread::spawn(move || {
        while let Some(heard) = listener.upgrade() {
            let samples = (0..960).filter_map(|_| sound.next());
            let peak = samples.fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
            heard.peak.store(peak.to_bits(), Ordering::SeqCst);
            drop(heard);
            std::thread::sleep(Duration::from_millis(1));
        }
    });
    Ok(Output::without_device(mixer, heard.failure.clone()))
}

impl Setup {
    fn new() -> Self {
        let heard = Arc::<Heard>::default();
        let listener = heard.clone();
        Self {
            dir: tempfile::tempdir().unwrap(),
            engine: AudioEngine::with_output(Box::new(move || fake_output(&listener))),
            heard,
        }
    }

    fn file(&self, name: &str, content: &[u8]) -> PathBuf {
        let path = self.dir.path().join(name);
        fs::write(&path, content).unwrap();
        path
    }

    fn play_wav(&self, seconds: u32) {
        let path = self.file("a.wav", &wav(seconds));
        let started = self.engine.play(track("wav"), path).unwrap();
        assert_eq!(started.status, Playing);
        assert_eq!(started.duration_ms, Some(u64::from(seconds) * 1000));
    }

    fn eventually(&self, what: &str, check: impl Fn(&PlaybackSnapshot) -> bool) {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(10) {
            if check(&self.engine.snapshot()) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("never happened: {what}, but {:?}", self.engine.snapshot());
    }

    fn assert_status(&self, status: PlaybackStatus) {
        assert_eq!(self.engine.snapshot().status, status);
    }
}

fn track(codec: &str) -> PlaybackTrack {
    PlaybackTrack {
        asset_id: EntityId::new(),
        recording_id: None,
        title: "Canada".into(),
        artist: None,
        release_id: None,
        release_title: None,
        codec: codec.into(),
        mime_type: mime_type_for_codec(codec).into(),
        duration_ms: None,
        byte_size: 0,
    }
}

#[test]
fn a_track_plays_until_its_end() {
    let setup = Setup::new();
    setup.assert_status(Idle);
    setup.play_wav(2);
    setup.eventually("it moves", |now| now.position_ms > 300);
    assert!(setup.heard.peak() > 0.4);
    setup.eventually("it ends", |now| now.status == Stopped);
    let end = setup.engine.snapshot();
    assert_eq!((end.position_ms, end.error), (0, None));
    assert_eq!(end.track.unwrap().title, "Canada", "it can be repeated");
    setup.play_wav(2);
    assert_eq!(setup.heard.opened.load(Ordering::SeqCst), 1);
}

#[test]
fn pausing_keeps_the_position() {
    let setup = Setup::new();
    setup.play_wav(600);
    setup.eventually("it moves", |now| now.position_ms > 100);
    assert_eq!(setup.engine.pause().unwrap().status, Paused);
    setup.eventually("silence", |_| setup.heard.peak() == 0.0);
    std::thread::sleep(Duration::from_millis(100));
    let paused = setup.engine.snapshot().position_ms;
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(setup.engine.snapshot().position_ms, paused);
    assert_eq!(setup.engine.resume().unwrap().status, Playing);
    setup.eventually("it goes on", |now| now.position_ms > paused);

    let stopped = setup.engine.stop().unwrap();
    assert_eq!((stopped.status, stopped.position_ms), (Stopped, 0));
    for request in [AudioEngine::pause, AudioEngine::resume, AudioEngine::stop] {
        assert_eq!(request(&setup.engine).unwrap().status, Stopped);
    }
}

#[test]
fn seeking_moves_within_the_track() {
    let setup = Setup::new();
    assert!(matches!(setup.engine.seek(5), Err(DsotError::Playback(_))));
    setup.play_wav(600);
    let now = setup.engine.seek(300_000).unwrap();
    assert!((300_000..310_000).contains(&now.position_ms), "{now:?}");
    setup.engine.pause().unwrap();
    let now = setup.engine.seek(10_000).unwrap();
    assert!((10_000..11_000).contains(&now.position_ms), "{now:?}");
    assert_eq!(now.status, Paused);
    setup.engine.resume().unwrap();
    setup.engine.seek(u64::MAX).unwrap();
    setup.eventually("it ends", |now| now.status == Stopped);
}

#[test]
fn volume_is_limited_and_survives_muting() {
    let setup = Setup::new();
    assert_eq!(setup.engine.set_volume(7.0).unwrap().volume, 1.0);
    assert_eq!(setup.engine.set_volume(-1.0).unwrap().volume, 0.0);
    setup.engine.set_volume(f32::NAN).unwrap_err();
    setup.engine.set_volume(0.5).unwrap();
    setup.play_wav(600);
    let loud = |low: f32, high: f32| {
        let heard = setup.heard.clone();
        setup.eventually("the loudness", move |_| {
            (low..=high).contains(&heard.peak())
        });
    };
    loud(0.2, 0.3);
    let muted = setup.engine.set_muted(true).unwrap();
    assert_eq!((muted.volume, muted.muted), (0.5, true));
    loud(0.0, 0.0);
    setup.engine.set_volume(1.0).unwrap();
    loud(0.0, 0.0);
    assert!(!setup.engine.set_muted(false).unwrap().muted);
    loud(0.4, 0.6);
}

#[test]
fn problems_are_reported_and_do_not_last() {
    let setup = Setup::new();
    let path = setup.file("a.flac", b"no audio at all");
    let error = setup.engine.play(track("flac"), path).unwrap_err();
    assert!(error.to_string().contains("flac"), "{error}");
    let failed = setup.engine.snapshot();
    assert_eq!(failed.status, Error);
    assert_eq!(failed.error, Some(error.to_string()));
    let missing = setup.dir.path().join("missing.opus");
    setup.engine.play(track("opus"), missing).unwrap_err();
    assert_eq!(setup.heard.opened.load(Ordering::SeqCst), 0);

    setup.play_wav(600);
    assert_eq!(setup.engine.snapshot().error, None);
    setup.heard.failure.report("unplugged".into());
    setup.eventually("it is noticed", |now| now.status == Error);
    let error = setup.engine.snapshot().error;
    assert_eq!(error.as_deref(), Some("unplugged"));
}

#[test]
fn a_computer_without_audio_device_says_so() {
    let none = || Err(DsotError::Playback("no audio device".into()));
    let engine = AudioEngine::with_output(Box::new(none));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.wav");
    fs::write(&path, wav(1)).unwrap();
    let result = engine.play(track("wav"), path);
    assert!(matches!(result, Err(DsotError::Playback(_))), "{result:?}");
    assert_eq!(engine.snapshot().status, Error);
    engine.set_volume(0.5).unwrap();
}

#[test]
fn opus_is_decoded_from_any_position() {
    let setup = Setup::new();
    let path = setup.file("a.opus", &opus());
    let mut source = open_file(&track("opus"), &path).unwrap();
    assert_eq!(source.total_duration(), Some(Duration::from_secs(2)));
    let samples: Vec<f32> = source.by_ref().collect();
    assert_eq!(samples.len(), 2 * 96_000);
    let peak = |samples: &[f32]| samples.iter().fold(0.0_f32, |a, b| a.max(b.abs()));
    assert!(peak(&samples[9600..19_200]) > 0.15);
    assert!(peak(&samples[120_000..]) < 0.01);
    source.try_seek(Duration::from_millis(500)).unwrap();
    let rest: Vec<f32> = source.by_ref().collect();
    assert_eq!(rest.len(), 2 * 72_000);
    let difference = samples[48_000..].iter().zip(&rest).map(|(a, b)| a - b);
    assert!(peak(&difference.collect::<Vec<_>>()) < 0.1);

    setup.engine.play(track("opus"), path).unwrap();
    setup.eventually("it ends", |now| now.status == Stopped);
    let damaged = setup.file("b.opus", &opus()[..60]);
    setup.engine.play(track("opus"), damaged).unwrap_err();
}
