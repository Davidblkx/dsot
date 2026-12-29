//! Importing, organizing and tagging files on one device.

#![cfg(target_os = "linux")]
#![cfg(test)]

#[cfg(test)]
mod common;
#[cfg(test)]
#[path = "common/musicbrainz.rs"]
mod musicbrainz;
#[allow(dead_code, reason = "shared with the tests of the core")]
#[cfg(test)]
#[path = "../../../crates/core/tests/common/s3.rs"]
mod s3;

use std::fs;
use std::path::PathBuf;

use common::{Device, audio};
use lofty::tag::ItemKey::{TrackArtist, TrackTitle};
use musicbrainz::{MockMusicBrainz, RELEASE};
use serde_json::Value;

/// A device with an empty volume `music` and a folder `downloads` that has two
/// tracks of an album and a single without one.
fn device() -> Device {
    let device = Device::new();
    device.add_volume("music", "managed");
    let dir = downloads(&device);
    audio::write_track(&dir.join("trust/a.wav"), 1, "1", "amazing grace");
    audio::write_track(&dir.join("trust/b.wav"), 2, "2", "canada");
    let single = [(TrackTitle, "Venus"), (TrackArtist, "Low")];
    audio::write(&dir.join("single/venus.wav"), &audio::wav(3), &single);
    device
}

fn downloads(device: &Device) -> PathBuf {
    device.path().join("downloads")
}

fn import(device: &Device, dir: &str, options: &[&str]) -> Vec<String> {
    let dir = downloads(device).join(dir).display().to_string();
    let args = ["file", "import", &dir, "--to", "music"];
    let args = args.iter().chain(options);
    args.map(ToString::to_string).collect()
}

fn text(device: &Device, args: &[String]) -> String {
    device.text(&args.iter().map(String::as_str).collect::<Vec<_>>())
}

fn array(value: &Value) -> &Vec<Value> {
    value.as_array().unwrap()
}

#[test]
fn files_are_imported_as_is_organized_and_tagged() {
    let device = device();
    let dry = text(&device, &import(&device, "", &["--as-is", "--dry-run"]));
    assert!(
        dry.contains("would import Low - Trust (as-is): 2 files to music"),
        "{dry}"
    );
    assert!(!device.path().join("music/Low").exists());

    let output = text(
        &device,
        &import(&device, "trust", &["--as-is", "--write-tags"]),
    );
    assert!(
        output.contains("imported Low - Trust (as-is): 2 files to music"),
        "{output}"
    );
    assert!(downloads(&device).join("trust/a.wav").exists());
    let args = ["--as-is", "--write-tags", "--move"];
    text(&device, &import(&device, "", &args));
    assert!(!downloads(&device).join("trust/a.wav").exists());
    assert!(!downloads(&device).join("single").exists());
    assert_eq!(array(&device.json(&["file", "list"])).len(), 3);

    let artists = device.json(&["artist", "list"]);
    assert_eq!(array(&artists).len(), 1);
    let artist = artists[0]["id"].as_str().unwrap();
    let recordings = device.json(&["recording", "list"]);
    let mut recordings = array(&recordings).iter();
    let venus = recordings.find(|r| r["title"] == "Venus").unwrap();
    let id = venus["id"].as_str().unwrap();
    assert!(device.text(&["recording", "show", id]).contains(artist));

    // Renaming the artist moves the files and is written into them.
    device.text(&["artist", "update", artist, "--name", "LOW"]);
    let plan = device.text(&["file", "organize", "music", "--dry-run"]);
    assert!(plan.contains(" -> LOW/Trust/"), "{plan}");
    assert!(plan.contains("3 to move, 0 unchanged"), "{plan}");
    assert!(!device.path().join("music/LOW").exists());
    let report = device.json(&["file", "organize", "music"]);
    assert_eq!(
        (&report["moved"], &report["unchanged"]),
        (&3.into(), &0.into())
    );
    assert!(device.path().join("music/LOW/Trust").exists());
    let output = device.text(&["file", "organize", "music"]);
    assert!(output.starts_with("0 moved, 3 unchanged"), "{output}");

    let output = device.text(&["file", "write-tags", "--volume", "music"]);
    assert_eq!(output, "3 updated, 0 unchanged\n");
    let releases = device.json(&["release", "list"]);
    let release = releases[0]["id"].as_str().unwrap();
    let summary = device.json(&["file", "write-tags", "--release", release]);
    assert_eq!(
        (&summary["updated"], &summary["unchanged"]),
        (&0.into(), &2.into())
    );

    // The single belongs to the artist, too.
    let player = device.add_volume("player", "managed");
    let report = device.json(&["file", "sync-to", "player", "--artist", artist]);
    assert_eq!(report["copied"], 3);
    assert!(player.join("LOW").exists());
}

#[test]
fn impossible_requests_are_refused() {
    let device = device();
    device.add_volume("usb", "read_only");
    let dir = downloads(&device).display().to_string();
    for (args, reason) in [
        (
            vec!["file", "import", &dir, "--as-is", "--mbid", RELEASE],
            "cannot be used",
        ),
        (
            vec!["file", "import", &dir, "--min-confidence", "2"],
            "from 0 to 1",
        ),
        (
            vec!["file", "import", &dir, "--as-is", "--to", "usb"],
            "usb",
        ),
        (
            vec![
                "file",
                "import",
                &dir,
                "--as-is",
                "--to",
                "usb",
                "--write-tags",
            ],
            "usb",
        ),
        (
            vec!["file", "import", "/nowhere", "--as-is", "--to", "music"],
            "/nowhere",
        ),
        (vec!["file", "organize", "usb"], "usb"),
        (vec!["file", "write-tags"], "required"),
        (vec!["file", "write-tags", "--volume", "usb"], "usb"),
        (
            vec![
                "file",
                "write-tags",
                "--volume",
                "music",
                "--release",
                RELEASE,
            ],
            "cannot be used",
        ),
    ] {
        let error = device.error(&args);
        assert!(error.contains(reason), "{args:?}: {error}");
    }
    assert_eq!(array(&device.json(&["artist", "list"])).len(), 0);
}

#[test]
fn albums_are_matched_or_wait_in_the_inbox() {
    let device = device();
    let server = MockMusicBrainz::start();
    device.configure(&format!("\n[musicbrainz]\nbase_url = \"{}\"\n", server.url));
    let args = import(&device, "", &["--write-tags"]);
    let output = text(&device, &args);
    assert!(
        output.contains("imported Low - Trust (match 1.00): 2 files"),
        "{output}"
    );
    assert!(
        output.contains("not imported: single (1 files)"),
        "{output}"
    );
    let hint = format!("single' --release-id musicbrainz:{RELEASE}");
    assert!(output.contains(&hint), "{output}");
    assert!(
        device
            .path()
            .join("music/Low/Trust/1-01 - Amazing Grace.wav")
            .exists()
    );
    let releases = device.json(&["release", "list"]);
    assert_eq!(releases[0]["mbid"], RELEASE);
    let inbox = device.json(&["inbox", "list"]);
    assert_eq!(array(&inbox).len(), 1);
    assert!(inbox[0]["content"].as_str().unwrap().contains(RELEASE));
    assert_eq!(array(&device.json(&["file", "list"])).len(), 2);

    // The user knows better: it is the first track of that release.
    let single = downloads(&device).join("single/venus.wav");
    let tags = [(TrackTitle, "Canada")];
    audio::write(&single, &audio::wav(3), &tags);
    let before = server.requests().len();
    let output = text(&device, &import(&device, "single", &["--mbid", RELEASE]));
    assert!(output.contains("(chosen release): 1 files"), "{output}");
    assert_eq!(server.requests().len(), before + 1);
    let pending = device.json(&["inbox", "list"]);
    assert!(array(&pending).is_empty(), "{pending}");
    let requests = server.requests();
    assert!(
        requests.iter().all(|r| r.starts_with("GET /ws/2/release")),
        "{requests:?}"
    );
}

#[test]
fn cloud_copies_protect_files_from_new_tags() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(s3::MockS3::start());
    let device = device();
    device.configure(&format!(
        "\n[storage.s3.cloud]\nbucket = \"music\"\nendpoint = \"{}\"\npath_style = true\n\
         mode = \"managed\"\naccess_key_id = \"id\"\nsecret_access_key = \"secret\"\n",
        server.endpoint
    ));
    text(&device, &import(&device, "single", &["--as-is"]));
    let files = device.json(&["file", "list"]);
    let id = files[0]["id"].as_str().unwrap();
    device.text(&["file", "upload", id, "--to", "cloud"]);
    let path = device.path().join("downloads/single/venus.wav");
    let original = fs::read(path).unwrap();
    let artists = device.json(&["artist", "list"]);
    let artist = artists[0]["id"].as_str().unwrap();
    device.text(&["artist", "update", artist, "--name", "LOW"]);

    let output = device.text(&["file", "write-tags", id]);
    assert!(
        output.contains("1 skipped") && output.contains("--force"),
        "{output}"
    );
    assert_eq!(
        device.json(&["file", "write-tags", id])["skipped_no_metadata"],
        1
    );
    let blake3 = |files: &Value| files[0]["blake3"].clone();
    assert_eq!(blake3(&device.json(&["file", "list"])), blake3(&files));
    let forced = device.json(&["file", "write-tags", id, "--force"]);
    assert_eq!(forced["updated"], 1);
    assert_ne!(blake3(&device.json(&["file", "list"])), blake3(&files));
    let stored: Vec<_> = server
        .keys()
        .iter()
        .filter_map(|k| server.object(k))
        .collect();
    assert_eq!(stored, [original]);
}
