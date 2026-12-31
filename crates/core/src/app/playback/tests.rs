//! From an entry of the library to a file that can be played.

use std::time::Duration;

use tempfile::TempDir;

use super::*;
use crate::app::{ScanRequest, TrackDetails};
use crate::config::ConfigLoadOptions;
use crate::model::{Artist, AudioCodec, Release, ReleaseGroup, Track};
use crate::storage::LibraryService;

#[allow(dead_code, reason = "shared with the integration tests")]
#[path = "../../../tests/common/audio.rs"]
mod audio;

struct Device {
    dir: TempDir,
    app: App,
}

/// The library knows the album "Trust" by Low with two tracks.
struct Album {
    release: Release,
    canada: EntityId,
    grace: EntityId,
}

impl Device {
    fn new(name: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("music")).unwrap();
        let config = dir.path().join("config.toml");
        let text = format!(
            "data_dir = '{0}/data'\n[device]\nname = \"{name}\"\n[network]\n\
             relay_enabled = false\nauto_sync_on_start = false\nauto_sync_interval_secs = 0\n\
             auto_sync_debounce_secs = 0\n[storage.local.default]\npath = '{0}/music'\n",
            dir.path().display()
        );
        std::fs::write(&config, text).unwrap();
        let app = App::open(ConfigLoadOptions {
            os_config_path: Some(config),
            ..Default::default()
        });
        Self {
            dir,
            app: app.unwrap(),
        }
    }

    async fn album(&self) -> Album {
        let add = |library: &mut LibraryService<'_>| {
            let artist = Artist::new("Low");
            let group = ReleaseGroup::new(artist.id, "Trust");
            let release = Release::new(group.id, "Trust");
            let (canada, grace) = (Recording::new("Canada"), Recording::new("Amazing Grace"));
            library.put(&artist)?;
            library.put(&group)?;
            library.put(&release)?;
            for (recording, position) in [(&canada, 1), (&grace, 2)] {
                library.put(recording)?;
                let title = recording.title.clone();
                library.put(&Track::new(release.id, recording.id, position, title))?;
            }
            Ok(Album {
                release,
                canada: canada.id,
                grace: grace.id,
            })
        };
        self.app.library(add).await.unwrap()
    }

    /// Index the files in the volume.
    async fn scan(&self) {
        self.app.scan(ScanRequest::default()).await.unwrap();
    }

    fn write(&self, name: &str, content: &[u8]) {
        let path = self.dir.path().join("music").join(name);
        audio::write(&path, content, &[]);
    }

    async fn assets(&self) -> Vec<AudioAsset> {
        self.app.list().await.unwrap()
    }

    /// Add a file and say what it is.
    async fn add(&self, name: &str, content: &[u8], recording: EntityId) -> AudioAsset {
        let known = self.assets().await;
        self.write(name, content);
        self.scan().await;
        let mut assets = self.assets().await;
        assets.retain(|asset| !known.contains(asset));
        let mut asset = assets.remove(0);
        asset.recording_id = Some(recording);
        self.put(&asset).await;
        asset
    }

    async fn put(&self, asset: &AudioAsset) {
        let asset = asset.clone();
        let put = self.app.library(move |library| library.put(&asset));
        put.await.unwrap();
    }

    async fn tracks(&self, album: &Album) -> Vec<TrackDetails> {
        self.app.release(album.release.id).await.unwrap().tracks
    }
}

#[tokio::test]
async fn a_file_of_this_device_is_described_and_played_in_place() {
    let device = Device::new("desk");
    let album = device.album().await;
    let asset = device.add("a.wav", &audio::wav(1), album.canada).await;
    let prepared = device.app.prepare_playback(asset.id).await.unwrap();
    assert_eq!(prepared.path, device.dir.path().join("music/a.wav"));
    assert!(!prepared.downloaded);
    let expected = PlaybackTrack {
        asset_id: asset.id,
        recording_id: Some(album.canada),
        title: "Canada".into(),
        artist: Some("Low".into()),
        release_id: Some(album.release.id),
        release_title: Some("Trust".into()),
        codec: "wav".into(),
        mime_type: "audio/wav".into(),
        duration_ms: Some(100),
        byte_size: 1644,
    };
    assert_eq!(prepared.track, expected);
    let same = device.app.prepare_recording_playback(album.canada).await;
    assert_eq!(same.unwrap(), prepared);
}

#[tokio::test]
async fn only_recordings_with_a_file_are_playable() {
    let device = Device::new("desk");
    let album = device.album().await;
    let asset = device.add("a.wav", &audio::wav(1), album.canada).await;
    let tracks = device.tracks(&album).await;
    let playable: Vec<_> = tracks.iter().map(|t| t.playable_asset_id).collect();
    assert_eq!(playable, [Some(asset.id), None]);
    let recording = device.app.recording(album.canada).await.unwrap();
    assert_eq!(recording.playable_asset_id, Some(asset.id));
    let found = device.app.search("canada".into()).await.unwrap();
    assert_eq!(found.playable_recordings, [album.canada]);
    let found = device.app.search("amazing".into()).await.unwrap();
    assert!(found.playable_recordings.is_empty());

    let error = device.app.prepare_recording_playback(album.grace).await;
    let error = error.unwrap_err().to_string();
    assert!(error.contains("Amazing Grace"), "{error}");
    let unknown = EntityId::new();
    for result in [
        device.app.prepare_playback(unknown).await,
        device.app.prepare_recording_playback(unknown).await,
    ] {
        assert!(matches!(result, Err(DsotError::NotFound { .. })));
    }

    let deleted = AudioAsset {
        deleted: true,
        ..asset
    };
    device.put(&deleted).await;
    let recording = device.app.recording(album.canada).await.unwrap();
    assert_eq!(recording.playable_asset_id, None);
}

#[tokio::test]
async fn unidentified_files_are_named_after_the_file() {
    let device = Device::new("desk");
    device.write("Unsorted/demo 3.wav", &audio::wav(1));
    device.scan().await;
    let asset = device.assets().await.remove(0);
    let track = device.app.playback_track(asset.id).await.unwrap();
    assert_eq!(
        (track.title.as_str(), track.recording_id),
        ("demo 3.wav", None)
    );
}

#[tokio::test]
async fn the_best_available_file_is_chosen() {
    let device = Device::new("desk");
    let album = device.album().await;
    let mp3 = device.add("a.mp3", &audio::mp3(9), album.canada).await;
    let mut remote = AudioAsset::new("ab".repeat(32), AudioCodec::Flac, 5);
    remote.recording_id = Some(album.canada);
    device.put(&remote).await;
    let best = async || {
        let recording = device.app.recording(album.canada).await.unwrap();
        recording.playable_asset_id.unwrap()
    };
    assert_eq!(best().await, mp3.id, "it is on this device");
    let wav = device.add("a.wav", &audio::wav(1), album.canada).await;
    assert_eq!(best().await, wav.id, "it is lossless");

    // The next best one is taken if a file got lost in the meantime.
    std::fs::remove_file(device.dir.path().join("music/a.wav")).unwrap();
    let prepared = device.app.prepare_recording_playback(album.canada).await;
    assert_eq!(prepared.unwrap().track.asset_id, mp3.id);
    std::fs::remove_file(device.dir.path().join("music/a.mp3")).unwrap();
    let result = device.app.prepare_recording_playback(album.canada).await;
    assert!(
        matches!(result, Err(DsotError::BlobNotAvailable { .. })),
        "{result:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn files_of_other_devices_are_fetched_unless_cancelled() {
    let (desk, laptop) = (Device::new("desk"), Device::new("laptop"));
    let album = desk.album().await;
    let asset = desk.add("a.wav", &audio::wav(1), album.canada).await;
    desk.app.start_network().await.unwrap();
    laptop.app.start_network().await.unwrap();
    let ticket = desk.app.invite().await.unwrap();
    laptop.app.pair(&ticket, false).await.unwrap();

    let progress = Progress::default();
    progress.cancel();
    let result = laptop
        .app
        .prepare_playback_watched(asset.id, &progress)
        .await;
    assert!(matches!(result, Err(DsotError::Aborted(_))), "{result:?}");
    let recording = album.canada;
    let result = laptop
        .app
        .prepare_recording_playback_watched(recording, &progress);
    assert!(matches!(result.await, Err(DsotError::Aborted(_))));
    assert!(
        !laptop
            .dir
            .path()
            .join("data/blobs")
            .join(&asset.blake3[..2])
            .exists()
    );

    let prepared = laptop
        .app
        .prepare_recording_playback(recording)
        .await
        .unwrap();
    assert!(prepared.downloaded);
    assert_eq!(std::fs::read(&prepared.path).unwrap(), audio::wav(1));
    let again = laptop.app.prepare_playback(asset.id).await.unwrap();
    assert_eq!((&again.path, again.downloaded), (&prepared.path, false));

    // Nobody else has it, and it is gone.
    std::fs::remove_file(again.path).unwrap();
    desk.app.stop_network().await.unwrap();
    let result = laptop.app.prepare_playback(asset.id);
    let result = tokio::time::timeout(Duration::from_secs(30), result).await;
    result.unwrap().unwrap_err();
}
