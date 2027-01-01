//! `dsot play`, as far as it goes without a sound.

#![cfg(target_os = "linux")]
#![cfg(test)]

#[cfg(test)]
mod common;

use common::{Device, audio};

const UNKNOWN: &str = "0193c8a0-0000-7000-8000-000000000000";

#[test]
fn what_cannot_be_played_is_explained() {
    let device = Device::new();
    let music = device.add_volume("music", "managed");
    // Only a header, so no sound is made on computers that could.
    audio::write(&music.join("a.flac"), &audio::flac(1), &[]);
    device.text(&["file", "scan"]);
    let help = device.text(&["play", "--help"]);
    assert!(help.contains("--volume"), "{help}");
    let id = device.json(&["file", "list"])[0]["id"].clone();
    let error = device.error(&["play", id.as_str().unwrap()]);
    if cfg!(not(feature = "audio")) {
        assert!(error.contains("without audio playback"), "{error}");
        return;
    }
    assert!(error.contains("cannot play this flac file"), "{error}");
    let error = device.error(&["play", UNKNOWN]);
    assert!(error.contains("no recording or audio file"), "{error}");
    let silent = device.id(&["recording", "add", "Silence"]);
    let error = device.error(&["play", &silent]);
    assert!(error.contains("no audio file"), "{error}");
    device.error(&["play", UNKNOWN, "--volume", "101"]);
    let error = device.error(&["play", UNKNOWN, "--volume", "50"]);
    assert!(error.contains("no recording or audio file"), "{error}");
    device.error(&["play"]);
    device.error(&["play", UNKNOWN, "--queue", UNKNOWN]);

    // The other one has no file either, so it is not tried.
    let add = ["playlist", "create", "Mix", "--recording", &silent];
    let playlist = device.id(&[&add[..], &["--recording", &silent]].concat());
    let error = device.error(&["play", "--playlist", &playlist, "--volume", "0"]);
    assert_eq!(
        error.matches("cannot play \"Silence\"").count(),
        1,
        "{error}"
    );
    let queue = device.json(&["queue", "show"]);
    assert_eq!(queue["source_playlist_id"], playlist.as_str());
    device.error(&["play", "--queue", queue["id"].as_str().unwrap()]);
    let error = device.error(&["play", "--release", UNKNOWN]);
    assert!(error.contains("not found"), "{error}");
}
