//! Files for the player of a phone.

#![cfg(test)]

#[allow(dead_code, reason = "shared with the tests of dsot-core")]
#[path = "../../core/tests/common/audio.rs"]
mod audio;

use dsot_ffi::{DsotApp, FfiError};

#[test]
fn tracks_are_prepared_for_the_player() {
    let dir = tempfile::tempdir().unwrap();
    let music = dir.path().join("music");
    let text = format!(
        "[network]\nenabled = false\n[storage.local.default]\npath = '{}'\n",
        music.display()
    );
    let config = dir.path().join("config.toml");
    std::fs::write(&config, text).unwrap();
    let file = music.join("1.wav");
    audio::write_track(&file, 1, "1", "Canada");
    let data = dir.path().join("data").display().to_string();
    let app = DsotApp::open(data, Some(config.display().to_string()), None).unwrap();
    app.storage_scan(vec![], false).unwrap();

    let found = app.search("canada".into()).unwrap();
    let recording = found.recordings[0].id.clone();
    let details = app.get_recording(recording.clone()).unwrap();
    let asset = details.playable_asset_id.unwrap();
    let prepared = app.prepare_playback(asset.clone()).unwrap();
    assert_eq!(prepared.path, file.display().to_string());
    assert_eq!(prepared.asset_id, asset);
    assert_eq!(prepared.recording_id.as_ref(), Some(&recording));
    assert_eq!(
        (prepared.title.as_str(), prepared.artist.as_deref()),
        ("Canada", Some("Low"))
    );
    assert_eq!(prepared.mime_type, "audio/wav");
    assert_eq!(prepared.duration_ms, Some(100));
    app.cancel_playback_preparation();
    let same = app.prepare_recording_playback(recording.clone()).unwrap();
    assert_eq!(same, prepared);

    std::fs::remove_file(file).unwrap();
    let error = app.prepare_recording_playback(recording).unwrap_err();
    assert!(matches!(error, FfiError::Unavailable { .. }), "{error}");
    let error = app.prepare_playback("bogus".into()).unwrap_err();
    assert!(matches!(error, FfiError::InvalidInput { .. }), "{error}");
}
