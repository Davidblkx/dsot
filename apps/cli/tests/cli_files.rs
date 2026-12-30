//! `dsot storage` and `dsot file` on one device.

#![cfg(target_os = "linux")]
#![cfg(test)]

#[cfg(test)]
mod common;

use std::fs;

use common::{Device, audio};

/// A device with two tracks in a read-only volume called `usb`.
fn device() -> Device {
    let device = Device::new();
    let usb = device.add_volume("usb", "read_only");
    audio::write_track(&usb.join("1.wav"), 1, "1", "Amazing Grace");
    audio::write_track(&usb.join("2.wav"), 2, "2", "Canada");
    device
}

#[test]
fn files_are_indexed_listed_and_pinned() {
    let device = device();
    device.text(&["init"]);
    let status = device.json(&["storage", "status"]);
    let rows = status.as_array().unwrap();
    let names: Vec<_> = rows.iter().map(|r| r["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["default", "usb", "_cache", "peers"]);
    assert!(rows.iter().all(|r| r["health"]["status"] == "available"));
    let text = device.text(&["storage", "status"]);
    assert!(text.contains("usb  local, read_only"), "{text}");

    let report = device.json(&["file", "scan"]);
    assert_eq!(report["added"], 2);
    assert_eq!(device.json(&["file", "scan", "usb"])["unchanged"], 2);
    let files = device.json(&["file", "list"]);
    assert_eq!(files.as_array().unwrap().len(), 2);
    let id = files[0]["id"].as_str().unwrap();
    let title = files[0]["title"].as_str().unwrap();
    let details = device.json(&["file", "show", id]);
    assert_eq!(details["title"], title);
    assert_eq!(details["local_files"][0]["volume_name"], "usb");
    let text = device.text(&["file", "show", id]);
    assert!(text.contains("wav, 0:00, 128 kbps, 2.7 KiB"), "{text}");
    let recording = files[0]["recording_id"].as_str().unwrap();
    let same = device.json(&["file", "list", "--recording", recording]);
    assert_eq!(same.as_array().unwrap().len(), 1);

    device.text(&["file", "pin", id]);
    let pinned = device.json(&["file", "list", "--pinned"]);
    assert_eq!(pinned.as_array().unwrap().len(), 1);
    assert_eq!(pinned[0]["id"], id);
    assert_eq!(device.json(&["file", "cache", "status"])["files"], 0);
    let pruned = device.json(&["file", "cache", "prune", "--max-bytes", "0"]);
    assert_eq!(pruned["evicted"], 0);
    device.text(&["file", "unpin", id]);
    assert_eq!(
        device.text(&["file", "list", "--pinned"]),
        "nothing found\n"
    );

    fs::remove_file(device.path().join("usb/1.wav")).unwrap();
    let count = |args: &[&str]| device.json(args).as_array().unwrap().len();
    assert_eq!(count(&["file", "list", "--local-only"]), 1);
    assert_eq!(count(&["file", "list"]), 2);
}

#[test]
fn moved_volumes_are_remapped_without_reading_files_again() {
    let device = device();
    let missing = Device::new().error(&["storage", "remap", "usb", "/"]);
    assert!(missing.contains("dsot config init"), "{missing}");
    device.configure("# keep me\n");
    device.json(&["file", "scan", "usb"]);
    let id = device.json(&["file", "list"])[0]["id"].to_string();
    let id = id.trim_matches('"');

    let new_path = device.path().join("mnt");
    fs::rename(device.path().join("usb"), &new_path).unwrap();
    let report = device.json(&["file", "scan", "usb"]);
    assert_eq!(report["volumes_skipped"][0]["volume"], "usb");
    let text = device.text(&["file", "show", id]);
    assert!(text.contains("(unavailable)"), "{text}");

    let new = new_path.to_str().unwrap();
    let report = device.json(&["storage", "remap", "usb", new]);
    assert_eq!(report["health"]["status"], "available");
    let config = fs::read_to_string(device.config_path()).unwrap();
    assert!(config.contains("# keep me") && config.contains(new));
    let details = device.json(&["file", "show", id]);
    let path = details["local_files"][0]["path"].as_str().unwrap();
    assert!(path.starts_with(new));
    let report = device.json(&["file", "scan", "usb"]);
    assert_eq!(
        (&report["unchanged"], &report["added"]),
        (&2.into(), &0.into())
    );

    let unknown = device.error(&["storage", "remap", "nope", new]);
    assert!(unknown.contains("no storage named"), "{unknown}");
}

#[test]
fn copies_go_to_managed_storages_only() {
    let device = device();
    let player = device.add_volume("player", "managed");
    device.json(&["file", "scan"]);
    let id = device.json(&["file", "list"])[0]["id"].to_string();
    let id = id.trim_matches('"');
    // Already here, so this works without a network.
    let fetched = device.json(&["file", "fetch", id]);
    assert_eq!(
        (&fetched["source"], &fetched["downloaded"]),
        (&"usb".into(), &false.into())
    );

    for args in [
        &["file", "upload", id, "--to", "usb"][..],
        &["file", "remove-copy", id, "--from", "usb"],
        &["file", "sync-to", "usb", "--all", "--delete"],
    ] {
        let error = device.error(args);
        assert!(
            error.contains("read-only") && error.contains("managed"),
            "{error}"
        );
        let args: Vec<_> = args
            .iter()
            .map(|a| if *a == "usb" { "nope" } else { a })
            .collect();
        let error = device.error(&args);
        assert!(error.contains("there are: default, player, usb"), "{error}");
    }
    assert_eq!(fs::read_dir(device.path().join("usb")).unwrap().count(), 2);

    let locator = device.json(&["file", "upload", id, "--to", "player"]);
    let locator = locator["locator"].as_str().unwrap();
    assert!(locator.starts_with("Low/Trust/1-0"), "{locator}");
    assert!(player.join(locator).exists());
    device.text(&["file", "remove-copy", id, "--from", "player"]);
    assert!(!player.join("Low").exists());
    let report = device.json(&["file", "sync-to", "player"]);
    assert_eq!(report["copied"], 2);
    let typo = device.error(&["file", "sync-to", "player", "--artist", id, "--delete"]);
    assert!(
        typo.contains("not found") || typo.contains("no artist"),
        "{typo}"
    );
    assert_eq!(
        device.json(&["file", "sync-to", "player"])["already_present"],
        2
    );
}

#[test]
fn dangling_files_are_listed_and_deleted() {
    let device = Device::new();
    let music = device.add_volume("music", "managed");
    device.add_volume("archive", "read_only");
    audio::write_track(&music.join("known.wav"), 1, "1", "Known");
    device.text(&["file", "scan"]);
    assert!(
        device
            .text(&["file", "dangling"])
            .contains("no dangling files")
    );
    let file = music.join("old/a.mp3");
    std::fs::create_dir(music.join("old")).unwrap();
    std::fs::write(&file, "audio").unwrap();

    let found = device.json(&["file", "dangling", "--volume", "music"]);
    assert_eq!(found["files"][0]["relative_path"], "old/a.mp3");
    assert!(file.exists(), "only listed");
    let refused = device.error(&["file", "dangling", "--volume", "archive", "--delete"]);
    assert!(refused.contains("read-only"), "{refused}");
    let report = device.json(&["file", "dangling", "--delete"]);
    assert_eq!(report["deleted"]["deleted_count"], 1);
    assert_eq!(report["deleted"]["freed_bytes"], 5);
    assert!(!music.join("old").exists() && music.join("known.wav").exists());
}

#[test]
fn storages_are_mirrored() {
    let device = Device::new();
    let music = device.add_volume("music", "read_only");
    let error = device.error(&["storage", "mirror"]);
    assert!(error.contains("auto_mirror"), "{error}");
    let archive = device.add_volume("archive", "managed");
    device.configure("auto_mirror = true\n");
    audio::write_track(&music.join("a.wav"), 1, "1", "Canada");
    device.text(&["file", "scan"]);
    let text = device.text(&["storage", "status"]);
    assert!(text.contains("mirrors everything, 1 pending"), "{text}");

    let report = device.json(&["storage", "mirror"]);
    assert_eq!(
        (&report["completed"], &report["skipped"]),
        (&1.into(), &0.into())
    );
    assert!(archive.join("Low/Trust/1-01 - Canada.wav").exists());
    let text = device.text(&["storage", "mirror", "--volume", "archive"]);
    assert!(text.starts_with("0 copied"), "{text}");
    let status = device.json(&["storage", "status"]);
    let rows = status.as_array().unwrap();
    let archive = rows.iter().find(|row| row["name"] == "archive").unwrap();
    assert_eq!(archive["auto_mirror"], true);
    assert_eq!(archive["mirror_pending"], 0);
    let refused = device.error(&["storage", "mirror", "--volume", "music"]);
    assert!(refused.contains("read-only"), "{refused}");
}
