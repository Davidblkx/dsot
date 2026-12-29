//! Moving the files of managed volumes to where their layout wants them.

#![cfg(test)]

#[cfg(test)]
mod common;

use std::fs;

use common::{Device, audio};
use dsot_core::DsotError;
use dsot_core::config::StorageMode;
use dsot_core::files::{MARKER_FILE, OrganizeOptions, OrganizeReport, organize_volume};
use dsot_core::model::{Artist, Recording, Release, ReleaseGroup, Track};

fn organize(device: &Device, dry_run: bool) -> OrganizeReport {
    organize_volume(&device.storage(), "music", OrganizeOptions { dry_run }).unwrap()
}

/// Two tracks of one album, in folders that say nothing about them.
fn messy_device() -> Device {
    let device = Device::new();
    let music = device.volume("music");
    audio::write_track(&music.join("new/deep/a.wav"), 1, "1", "Amazing Grace");
    audio::write_track(&music.join("b.wav"), 2, "2", "Canada");
    device.scan();
    device
}

#[test]
fn files_follow_the_catalog_and_the_layout() {
    let mut device = messy_device();
    let before = (device.root(), device.paths("music"));
    let report = organize(&device, true);
    let moves: Vec<_> = report
        .planned
        .iter()
        .map(|m| (m.from.as_str(), m.to.as_str()))
        .collect();
    assert_eq!(
        moves,
        [
            ("b.wav", "Low/Trust/1-02 - Canada.wav"),
            ("new/deep/a.wav", "Low/Trust/1-01 - Amazing Grace.wav"),
        ]
    );
    assert_eq!((report.moved, report.removed_dirs), (0, 0));
    assert_eq!((device.root(), device.paths("music")), before);
    assert!(device.volume("music").join("new/deep/a.wav").exists());

    let report = organize(&device, false);
    assert_eq!((report.moved, report.removed_dirs), (2, 2));
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    let music = device.volume("music");
    assert!(!music.join("new").exists() && music.join(MARKER_FILE).exists());

    // A new name, date and layout.
    let mut artist: Artist = device.list().remove(0);
    artist.name = "LOW".into();
    device.put(&artist);
    let mut release: Release = device.list().remove(0);
    release.release_date = Some("2002-09-24".into());
    device.put(&release);
    device.config.storage.local.get_mut("music").unwrap().layout =
        "{artist}/{year} - {album}/{disc_prefix}{track:02} - {title}.{ext}".into();
    let root = device.root();
    let hashes = |device: &Device| {
        let mut hashes: Vec<_> = device
            .local_files("music")
            .into_iter()
            .map(|f| (f.blake3, f.mtime_ms))
            .collect();
        hashes.sort();
        hashes
    };
    let indexed = hashes(&device);
    let report = organize(&device, false);
    assert_eq!((report.moved, report.removed_dirs), (2, 2));
    assert_eq!(
        device.paths("music"),
        [
            "LOW/2002 - Trust/01 - Amazing Grace.wav",
            "LOW/2002 - Trust/02 - Canada.wav"
        ]
    );
    assert_eq!((device.root(), hashes(&device)), (root, indexed));
    assert_eq!(device.scan().unchanged, 2, "nothing to read again");
    let report = organize(&device, false);
    assert_eq!((report.unchanged, report.planned.len()), (2, 0));
}

#[test]
fn files_with_the_same_name_are_all_kept() {
    let device = Device::new();
    let music = device.volume("music");
    for (name, seed) in [("x.wav", 1), ("y.wav", 2)] {
        audio::write_track(&music.join(name), seed, "1", "Canada");
    }
    device.scan();
    fs::create_dir_all(music.join("Low/Trust")).unwrap();
    let report = organize(&device, false);
    assert_eq!((report.moved, report.errors.len()), (2, 0));
    let paths = device.paths("music");
    assert!(
        paths[0].starts_with("Low/Trust/1-01 - Canada ["),
        "{paths:?}"
    );
    assert_eq!(paths[1], "Low/Trust/1-01 - Canada.wav");
    assert_eq!(organize(&device, false).unchanged, 2, "stable");

    // Something DSOT does not know about is not replaced either.
    let mut track: Track = device.list().remove(0);
    track.title = "Point of Disgust".into();
    device.put(&track);
    let foreign = music.join("Low/Trust/1-01 - Point of Disgust.wav");
    fs::write(&foreign, "mine").unwrap();
    let report = organize(&device, false);
    assert_eq!((report.moved, report.errors.len()), (2, 0));
    assert_eq!(fs::read(&foreign).unwrap(), b"mine");
    assert_eq!(device.scan().pruned, 0);
}

#[test]
fn files_can_swap_names() {
    let mut device = messy_device();
    device.config.storage.local.get_mut("music").unwrap().layout = "{track}.{ext}".into();
    organize(&device, false);
    assert_eq!(device.paths("music"), ["1.wav", "2.wav"]);
    for mut track in device.list::<Track>() {
        track.position += 1;
        device.put(&track);
    }
    let report = organize(&device, false);
    assert_eq!((report.moved, report.errors.len()), (2, 0));
    assert_eq!(device.paths("music"), ["2.wav", "3.wav"]);
    for mut track in device.list::<Track>() {
        track.position = 5 - track.position;
        device.put(&track);
    }
    organize(&device, false);
    organize(&device, false);
    assert_eq!(device.paths("music"), ["2.wav", "3.wav"]);
    assert_eq!(device.scan().unchanged, 2);
}

#[test]
fn compilations_are_not_torn_apart() {
    let device = messy_device();
    let artist = Artist::new("Various Artists");
    let group = ReleaseGroup::new(artist.id, "Hits");
    let release = Release::new(group.id, "Hits");
    device.put(&artist);
    device.put(&group);
    device.put(&release);
    for (index, recording) in device.list::<Recording>().iter().enumerate() {
        let position = 7 + u32::try_from(index).unwrap();
        device.put(&Track::new(
            release.id,
            recording.id,
            position,
            &recording.title,
        ));
    }
    let music = device.volume("music");
    let other = Track::new(release.id, Recording::new("Other").id, 9, "Other");
    device.put(&other);
    fs::create_dir_all(music.join("hits")).unwrap();
    fs::rename(music.join("new/deep/a.wav"), music.join("hits/a.wav")).unwrap();
    device.scan();
    organize(&device, false);
    // On its own, a file belongs to the release that was known first.
    assert!(device.paths("music")[0].starts_with("Low/Trust/"));

    // In a folder with other files of the compilation, it stays with them.
    fs::create_dir_all(music.join("Various Artists/Hits")).unwrap();
    audio::write(
        &music.join("Various Artists/Hits/1-09 - Other.wav"),
        &audio::wav(9),
        &[],
    );
    fs::rename(
        music.join("Low/Trust/1-02 - Canada.wav"),
        music.join("Various Artists/Hits/renamed.wav"),
    )
    .unwrap();
    device.scan();
    let mut recording = Recording::new("Other");
    recording.id = other.recording_id;
    device.put(&recording);
    let hash = blake3::hash(&audio::wav(9)).to_hex().to_string();
    let mut asset = device
        .with(|s| s.library().find_asset_by_blake3(&hash))
        .unwrap();
    asset.recording_id = Some(recording.id);
    device.put(&asset);
    organize(&device, false);
    let paths = device.paths("music");
    let hits = paths
        .iter()
        .filter(|p| p.starts_with("Various Artists/Hits/"));
    assert_eq!(hits.count(), 2, "{paths:?}");
}

#[test]
fn unknown_changed_and_foreign_files_stay() {
    let mut device = messy_device();
    let music = device.volume("music");
    audio::write(&music.join("untagged.wav"), &audio::wav(3), &[]);
    device.scan();
    fs::write(music.join("b.wav"), audio::wav(4)).unwrap();
    fs::write(music.join("new/deep/cover.jpg"), "image").unwrap();
    let report = organize(&device, false);
    assert_eq!(
        (report.moved, report.unchanged, report.removed_dirs),
        (1, 1, 0)
    );
    assert_eq!(report.errors[0].item, "b.wav");
    assert!(music.join("b.wav").exists() && music.join("untagged.wav").exists());
    assert!(music.join("new/deep/cover.jpg").exists());

    let run = |device: &Device, name: &str| {
        organize_volume(&device.storage(), name, OrganizeOptions::default())
    };
    device.add_volume("archive", StorageMode::ReadOnly);
    assert!(matches!(
        run(&device, "archive"),
        Err(DsotError::StorageReadOnly(_))
    ));
    assert!(matches!(
        run(&device, "nope"),
        Err(DsotError::BackendNotConfigured(_))
    ));
    fs::rename(&music, device.dir.path().join("away")).unwrap();
    let files = device.local_files("music");
    assert!(matches!(
        run(&device, "music"),
        Err(DsotError::StorageUnavailable { .. })
    ));
    assert_eq!(device.local_files("music"), files);
}
