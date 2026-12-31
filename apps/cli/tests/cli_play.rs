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
}
