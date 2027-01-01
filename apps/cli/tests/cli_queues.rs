//! Playlists and queues through the compiled binary.

#![cfg(target_os = "linux")]
#![cfg(test)]

#[cfg(test)]
mod common;

use common::Device;
use serde_json::Value;

fn titles(list: &Value) -> Vec<&str> {
    let items = list["items"].as_array().unwrap();
    items
        .iter()
        .map(|item| item["title"].as_str().unwrap())
        .collect()
}

#[test]
fn playlists_and_queues_are_managed() {
    let device = Device::new();
    let [a, b] = ["A", "B"].map(|title| device.id(&["recording", "add", title]));
    let playlist = device.id(&["playlist", "create", "Mix", "--description", "both"]);
    let added = device.json(&["playlist", "add", &playlist, &a, &b]);
    assert_eq!(titles(&added), ["A", "B"]);
    device.error(&["playlist", "add", &playlist]);
    let text = device.text(&["playlist", "show", &playlist]);
    assert!(
        text.contains("Description: both") && text.contains("A (?)  (no file)"),
        "{text}"
    );
    let copy = device.id(&["playlist", "duplicate", &playlist, "--name", "Copy"]);
    let text = device.text(&["playlist", "list"]);
    assert!(text.contains("Copy (both)  [2 tracks, 0:00]"), "{text}");
    assert!(device.text(&["search", "mix"]).contains("Playlists:"));
    device.text(&["playlist", "delete", &copy]);

    assert!(device.text(&["queue", "show"]).contains("no queue"));
    assert_eq!(device.json(&["queue", "list"]), serde_json::json!([]));
    // There is nothing that could be played, but the queue is there.
    device.error(&["play", "--playlist", &playlist]);
    if cfg!(not(feature = "audio")) {
        return;
    }
    let queue = device.id(&["queue", "show"]);
    let text = device.text(&["queue", "list"]);
    assert!(
        text.contains(", in use  [2 tracks, 0:00]  (here)"),
        "{text}"
    );
    let text = device.text(&["queue", "show", &queue]);
    assert!(text.contains("Loop: off\nCurrent track: A"), "{text}");
    assert_eq!(
        titles(&device.json(&["queue", "shuffle", &queue])),
        ["A", "B"]
    );
    device.text(&["playlist", "add", &playlist, &a]);
    assert_eq!(
        titles(&device.json(&["queue", "resume", &queue])),
        ["A", "B"]
    );
    let synced = device.json(&["queue", "sync-to-playlist", &queue, &playlist]);
    assert_eq!(titles(&synced), ["A", "B", "A"]);
    let saved = device.json(&["queue", "save-as-playlist", &queue, "Saved"]);
    assert_eq!(titles(&saved), ["A", "B", "A"]);
    device.text(&["queue", "delete", &queue]);
    device.error(&["queue", "show", &queue]);
}
