//! Files that the library does not know.

#![cfg(test)]

mod common;

use std::fs;
use std::path::Path;

use common::Device;
use common::audio::write_track;
use dsot_core::DsotError;
use dsot_core::config::StorageMode;
use dsot_core::files::*;
use dsot_core::model::AudioAsset;

fn write(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "audio").unwrap();
}

fn found(device: &Device) -> Vec<String> {
    let report = find_dangling_files(&device.storage(), None).unwrap();
    let files = report.files.into_iter();
    files
        .map(|file| format!("{}/{}", file.volume, file.relative_path))
        .collect()
}

fn delete(device: &Device, volume: &str, paths: &[&str]) -> DeleteDanglingReport {
    let targets: Vec<_> = paths
        .iter()
        .map(|path| DanglingFileRef {
            volume: volume.into(),
            relative_path: (*path).into(),
        })
        .collect();
    delete_dangling_files(&device.storage(), &targets).unwrap()
}

#[test]
fn only_unknown_audio_files_of_managed_volumes_are_found() {
    let mut device = Device::new();
    device.add_volume("archive", StorageMode::ReadOnly);
    let music = device.volume("music");
    write_track(&music.join("known.wav"), 1, "1", "Known");
    device.scan();
    for path in [
        "b/new.mp3",
        "a.FLAC",
        "cover.jpg",
        ".hidden/x.mp3",
        ".x.mp3",
    ] {
        write(&music.join(path));
    }
    write(&device.volume("archive").join("old.mp3"));

    assert_eq!(found(&device), ["music/a.FLAC", "music/b/new.mp3"]);
    let report = find_dangling_files(&device.storage(), Some("music")).unwrap();
    assert_eq!((report.files.len(), report.total_bytes), (2, 10));
    let error = find_dangling_files(&device.storage(), Some("archive")).unwrap_err();
    assert!(matches!(&error, DsotError::InvalidInput(text) if text.contains("read-only")));
    let error = find_dangling_files(&device.storage(), Some("nope")).unwrap_err();
    assert!(matches!(error, DsotError::BackendNotConfigured(_)));
}

#[test]
fn files_of_deleted_entries_are_found_and_forgotten() {
    let device = Device::new();
    let music = device.volume("music");
    write_track(&music.join("a.wav"), 1, "1", "A");
    device.scan();
    assert!(found(&device).is_empty());
    let asset = device.asset();
    device.with(|s| s.library().delete::<AudioAsset>(asset.id));
    assert_eq!(found(&device), ["music/a.wav"]);
    assert_eq!(delete(&device, "music", &["a.wav"]).deleted_count, 1);
    assert!(device.paths("music").is_empty() && !music.join("a.wav").exists());
}

#[test]
fn volumes_that_do_not_advertise_their_files_are_safe() {
    let mut device = Device::new();
    let usb = device.add_volume("usb", StorageMode::Managed);
    usb.advertise_to_peers = false;
    write_track(&device.volume("usb").join("a.wav"), 1, "1", "A");
    device.scan();
    assert!(found(&device).is_empty());
}

#[test]
fn deleting_removes_empty_folders_but_never_the_volume() {
    let device = Device::new();
    let music = device.volume("music");
    write(&music.join("artist/album/1.mp3"));
    write(&music.join("artist/album/2.mp3"));
    write(&music.join("other/3.mp3"));
    write(&music.join("other/cover.jpg"));
    let report = delete(&device, "music", &["artist/album/1.mp3", "other/3.mp3"]);
    assert_eq!((report.deleted_count, report.freed_bytes), (2, 10));
    assert!(music.join("artist/album/2.mp3").exists());
    assert!(music.join("other/cover.jpg").exists());
    delete(&device, "music", &["artist/album/2.mp3"]);
    assert!(!music.join("artist").exists() && music.is_dir());
    assert!(found(&device).is_empty());
}

#[test]
fn nothing_else_can_be_deleted() {
    let mut device = Device::new();
    device.add_volume("archive", StorageMode::ReadOnly);
    let (music, archive) = (device.volume("music"), device.volume("archive"));
    write_track(&music.join("known.wav"), 1, "1", "Known");
    device.scan();
    write(&archive.join("old.mp3"));
    write(&music.join("notes.txt"));
    let absolute = archive.join("old.mp3").display().to_string();
    let bad = [
        "known.wav",
        "../archive/old.mp3",
        "a/../../archive/old.mp3",
        absolute.as_str(),
        "notes.txt",
        ".dsot-volume",
        "gone.mp3",
        "",
    ];
    let report = delete(&device, "music", &bad);
    assert_eq!((report.deleted_count, report.skipped.len()), (0, bad.len()));
    for volume in ["archive", "nope"] {
        assert_eq!(delete(&device, volume, &["old.mp3"]).skipped.len(), 1);
    }
    assert!(archive.join("old.mp3").exists() && music.join("known.wav").exists());
    assert!(music.join("notes.txt").exists() && music.join(".dsot-volume").exists());
}

#[cfg(unix)]
#[test]
fn links_are_not_followed() {
    let mut device = Device::new();
    device.add_volume("archive", StorageMode::ReadOnly);
    let (music, archive) = (device.volume("music"), device.volume("archive"));
    write(&archive.join("old.mp3"));
    std::os::unix::fs::symlink(&archive, music.join("link")).unwrap();
    std::os::unix::fs::symlink(archive.join("old.mp3"), music.join("old.mp3")).unwrap();
    assert!(found(&device).is_empty());
    let report = delete(&device, "music", &["link/old.mp3", "old.mp3"]);
    assert_eq!((report.deleted_count, report.skipped.len()), (0, 2));
    assert!(archive.join("old.mp3").exists());
}

#[test]
fn overlapping_volumes_protect_each_other() {
    let mut device = Device::new();
    let music = device.volume("music");
    fs::create_dir(music.join("archive")).unwrap();
    device.add_volume("archive", StorageMode::ReadOnly).path = music.join("archive");
    write(&music.join("archive/old.mp3"));
    assert!(found(&device).is_empty());
    assert_eq!(
        delete(&device, "music", &["archive/old.mp3"]).deleted_count,
        0
    );

    // The other way round, the outer volume may know the files.
    device.add_volume("outer", StorageMode::ReadOnly).path = device.dir.path().to_path_buf();
    write_track(&music.join("a.wav"), 1, "1", "A");
    scan_volumes(&device.storage(), &["outer".into()], ScanOptions::default()).unwrap();
    assert!(found(&device).is_empty());
    assert!(music.join("archive/old.mp3").exists());
}

#[test]
fn volumes_that_are_away_are_skipped() {
    let mut device = Device::new();
    device.add_volume("usb", StorageMode::Managed);
    device.scan();
    fs::remove_dir_all(device.volume("usb")).unwrap();
    let report = find_dangling_files(&device.storage(), None).unwrap();
    assert_eq!(report.volumes_skipped[0].volume, "usb");
    let error = find_dangling_files(&device.storage(), Some("usb")).unwrap_err();
    assert!(matches!(error, DsotError::StorageUnavailable { .. }));
}
