//! Albums, composers and virtual editions through the compiled binary.

#![cfg(target_os = "linux")]
#![cfg(test)]

#[cfg(test)]
mod common;
#[allow(dead_code, reason = "shared with the tests of the core")]
#[cfg(test)]
#[path = "../../../crates/core/tests/common/http.rs"]
mod http;

use common::Device;
use http::{MockHttp, Response};
use serde_json::{Value, json};

/// An artist, an album of theirs, and its release.
fn album(device: &Device) -> (String, String, String) {
    let artist = device.id(&["artist", "add", "Miles Davis"]);
    let title = "Kind of Blue";
    let group = ["release-group", "add", title, "--artist", &artist];
    let group = device.id(&group);
    let release = ["release", "add", "Deluxe", "--release-group", &group];
    let release = device.id(&[&release[..], &["--date", "2009"]].concat());
    (artist, group, release)
}

#[test]
fn albums_have_a_year_a_default_and_composers() {
    let device = Device::new();
    let (_, group, release) = album(&device);
    let text = device.text(&["album", "list"]);
    let expected = format!("Miles Davis - Kind of Blue (2009) [unknown]  release {release}");
    assert!(text.contains(&expected), "{text}");

    let other = device.id(&["release", "add", "Other", "--release-group", &group]);
    let opens = || device.json(&["album", "list"])[0]["effective_release_id"].clone();
    assert_eq!(opens(), Value::Null);
    device.text(&["album", "set-default", &group, &other]);
    assert_eq!(opens(), other.as_str());
    device.text(&["album", "set-default", &group, "--clear"]);
    assert_eq!(opens(), Value::Null);
    device.error(&["album", "set-default", &group]);
    device.error(&["album", "set-default", &group, &group]);
    let set = device.json(&["album", "set-year", &group, "1959"]);
    assert_eq!(set["first_release_year"], 1959);
    device.error(&["album", "set-year", &group, "59"]);

    let add = [
        "composer",
        "add",
        "Bill Evans",
        "--sort-name",
        "Evans, Bill",
    ];
    let composer = device.id(&add);
    device.error(&["composer", "add", " "]);
    let set = device.json(&["album", "set-composers", &group, &composer]);
    assert_eq!(set[0]["name"], "Bill Evans");
    let shown = device.text(&["composer", "show", &composer]);
    assert!(shown.contains("Sort name: Evans, Bill"), "{shown}");
    assert!(shown.contains("Kind of Blue (1959)"), "{shown}");
    let listed = device.text(&["composer", "list"]);
    assert!(listed.contains("Bill Evans  [1 albums]"), "{listed}");
    assert!(device.text(&["search", "evans"]).contains("Composers:"));
    device.text(&["album", "set-composers", &group]);
    assert_eq!(device.json(&["composer", "list"])[0]["album_count"], 0);
    device.text(&["composer", "delete", &composer]);
    device.error(&["composer", "show", &composer]);
}

#[test]
fn an_edition_is_created_from_a_catalog() {
    let server = MockHttp::start(|_, _| {
        let track = |id: u32, title: &str| {
            json!({ "id": id, "title": title, "duration": 60, "disk_number": 1,
                "track_position": id, "artist": { "id": 1, "name": "Miles Davis" } })
        };
        let tracks = [track(1, "So What"), track(2, "All Blues")];
        Response::json(&json!({ "id": 5, "title": "Kind of Blue", "nb_tracks": 2,
            "release_date": "1959-08-17", "record_type": "album",
            "artist": { "id": 1, "name": "Miles Davis" }, "tracks": { "data": tracks } }))
    });
    let device = Device::new();
    let (_, group, source) = album(&device);
    let recording = device.id(&["recording", "add", "So What"]);
    let track = [
        "track",
        "add",
        "--release",
        &source,
        "--recording",
        &recording,
    ];
    device.id(&[&track[..], &["--position", "4"]].concat());

    let from = ["--from", "deezer:5", "--set-default"];
    let args = [&["release", "create-edition", &source][..], &from].concat();
    let run = |args: &[&str]| {
        let mut command = device.command(args);
        command.env("DSOT_DEEZER_BASE_URL", &server.url);
        command.output().unwrap()
    };
    let output = run(&args);
    let text = String::from_utf8([output.stdout, output.stderr].concat()).unwrap();
    assert!(output.status.success(), "{text}");
    for line in [
        "virtual edition)",
        "1-01 So What  [exact]",
        "1-02 All Blues  [no file]",
        "1 of 2 tracks have a recording",
    ] {
        assert!(text.contains(line), "{line}: {text}");
    }
    let albums = device.json(&["album", "list"]);
    assert_eq!(albums[0]["release_count"], 2);
    let edition = albums[0]["effective_release_id"].as_str().unwrap();
    assert_ne!(edition, source);
    let shown = device.json(&["release", "show", edition]);
    assert_eq!(shown["derived_from_release_id"], source.as_str());
    assert_eq!(shown["tracks"][0]["recording_id"], recording.as_str());
    assert!(
        device
            .text(&["release-group", "show", &group])
            .contains("Default release:")
    );
    assert!(!run(&args).status.success(), "it is there already");
}
