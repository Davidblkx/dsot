//! Offline indexing of generated audio files.

#![cfg(test)]

#[cfg(test)]
mod common;

use std::fs;

use common::{Device, audio};
use dsot_core::DsotError;
use dsot_core::config::StorageMode;
use dsot_core::files::{MARKER_FILE, ScanOptions, scan_volumes};
use dsot_core::model::{
    Artist, AudioAsset, AudioCodec, InboxItem, InboxKind, Mbid, Recording, Release, ReleaseGroup,
    Track,
};
use lofty::tag::ItemKey;

#[test]
fn tagged_files_create_and_link_catalog_entries() {
    let device = Device::new();
    let music = device.volume("music");
    audio::write_track(
        &music.join("Low/01.wav"),
        1,
        "1",
        "(That's How You Sing) Amazing Grace",
    );
    audio::write_track(&music.join("Low/02.WAV"), 2, "2/13", "Canada");
    fs::write(music.join("cover.jpg"), "not audio").unwrap();
    audio::write_track(&music.join(".Trash/03.wav"), 3, "3", "Deleted");

    let report = device.scan();
    assert_eq!((report.scanned, report.added), (2, 2), "{report:?}");
    assert!(report.errors.is_empty());
    assert_eq!(device.paths("music"), ["Low/01.wav", "Low/02.WAV"]);
    assert_eq!(device.list::<Artist>().len(), 1);
    assert_eq!(device.list::<ReleaseGroup>().len(), 1);
    assert_eq!(device.list::<Release>().len(), 1);
    let tracks: Vec<Track> = device.list();
    assert_eq!(tracks.len(), 2);
    for asset in device.list::<AudioAsset>() {
        let track = tracks
            .iter()
            .find(|t| Some(t.recording_id) == asset.recording_id);
        assert!(track.is_some());
        assert_eq!(asset.codec, AudioCodec::Wav);
        assert_eq!(asset.sample_rate_hz, Some(8000));
        assert_eq!(asset.channels, Some(1));
        assert_eq!(asset.duration_ms, Some(100));
        assert!(device.is_offered(&asset));
    }
}

#[test]
fn other_formats_and_encodings_share_the_recording() {
    let device = Device::new();
    let music = device.volume("music");
    audio::write_track(&music.join("a.wav"), 1, "2", "Canada");
    let tags = [
        (ItemKey::TrackTitle, "CANADA"),
        (ItemKey::TrackArtist, "low"),
        (ItemKey::AlbumTitle, "trust"),
        (ItemKey::TrackNumber, "2"),
    ];
    audio::write(&music.join("b.mp3"), &audio::mp3(20), &tags);
    audio::write(&music.join("c.flac"), &audio::flac(1), &tags);
    let report = device.scan();
    assert_eq!(report.added, 3, "{report:?}");
    let recording = device.list::<Recording>().remove(0);
    assert_eq!(device.list::<Recording>().len(), 1);
    let mut codecs: Vec<_> = device
        .with(|s| s.library().assets_of(recording.id))
        .into_iter()
        .map(|asset| asset.codec.to_string())
        .collect();
    codecs.sort();
    assert_eq!(codecs, ["flac", "mp3", "wav"]);
}

#[test]
fn identifiers_take_precedence_over_names() {
    let device = Device::new();
    let mbid: Mbid = "b1a9c0e9-d987-4042-ae91-78d6a3267d69".parse().unwrap();
    let by_mbid = Recording {
        mbid: Some(mbid),
        ..Recording::new("Known by MBID")
    };
    let by_isrc = Recording {
        isrc: Some("US-SUB-02-00001".into()),
        ..Recording::new("Known by ISRC")
    };
    device.put(&by_mbid);
    device.put(&by_isrc);
    let music = device.volume("music");
    let mbid = mbid.to_string();
    let file = |name: &str, seed, tags: &[(ItemKey, &str)]| {
        audio::write(&music.join(name), &audio::wav(seed), tags);
    };
    let title = (ItemKey::TrackTitle, "Another title");
    file(
        "1.wav",
        1,
        &[title, (ItemKey::MusicBrainzRecordingId, &mbid)],
    );
    file("2.wav", 2, &[title, (ItemKey::Isrc, "USSUB0200001")]);
    let new_id = "11111111-d987-4042-ae91-78d6a3267d69";
    file(
        "New one.wav",
        3,
        &[(ItemKey::MusicBrainzRecordingId, new_id)],
    );
    assert_eq!(device.scan().added, 3);

    let linked = |id| device.with(|s| s.library().assets_of(id)).len();
    assert_eq!((linked(by_mbid.id), linked(by_isrc.id)), (1, 1));
    let recordings: Vec<Recording> = device.list();
    assert_eq!(recordings.len(), 3);
    let new = recordings.iter().find(|r| r.title == "New one").unwrap();
    assert_eq!(new.mbid.unwrap().to_string(), new_id);
}

#[test]
fn files_without_an_album_are_linked_to_their_artist() {
    let device = Device::new();
    let tags = [
        (ItemKey::TrackTitle, "Canada"),
        (ItemKey::TrackArtist, "Low"),
    ];
    let path = device.volume("music").join("single.wav");
    audio::write(&path, &audio::wav(1), &tags);
    device.scan();
    let artist = device.list::<Artist>().remove(0);
    let recording = device.list::<Recording>().remove(0);
    assert_eq!(recording.artist_id, Some(artist.id));
    let assets = device.with(|s| s.library().assets_of_artist(artist.id));
    assert_eq!(assets, [device.asset()]);
}

#[test]
fn untagged_files_are_queued_once_without_their_path() {
    let device = Device::new();
    let path = device.volume("music").join("private folder/take 1.wav");
    audio::write(&path, &audio::wav(1), &[]);
    assert_eq!(device.scan().inbox_queued, 1);
    let asset = device.asset();
    assert_eq!(asset.recording_id, None);
    fs::write(path.with_file_name("copy.wav"), audio::wav(1)).unwrap();
    fs::File::open(&path)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH)
        .unwrap();
    let report = device.scan();
    assert_eq!(
        (report.added, report.updated, report.inbox_queued),
        (1, 1, 0)
    );
    let inbox: Vec<InboxItem> = device.list();
    assert_eq!(inbox.len(), 1);
    assert_eq!(inbox[0].kind, InboxKind::File);
    assert_eq!(inbox[0].content, format!("take 1.wav (asset {})", asset.id));
}

#[test]
fn rescanning_changes_nothing() {
    let device = Device::new();
    let music = device.volume("music");
    audio::write_track(&music.join("a.wav"), 1, "1", "A");
    audio::write(&music.join("b.wav"), &audio::wav(2), &[]);
    device.scan();
    let root = device.root();
    let report = device.scan();
    assert_eq!((report.unchanged, report.added, report.updated), (2, 0, 0));
    assert_eq!(device.root(), root);
}

#[test]
fn unavailable_volumes_keep_their_files() {
    let mut device = Device::new();
    device.add_volume("archive", StorageMode::ReadOnly);
    let original = device.volume("music").join("a.wav");
    audio::write_track(&original, 1, "1", "A");
    fs::copy(&original, device.volume("archive").join("a.wav")).unwrap();
    device.scan();
    assert!(device.volume("music").join(MARKER_FILE).exists());
    assert!(!device.volume("archive").join(MARKER_FILE).exists());
    let root = device.root();
    let assert_kept = |device: &Device| {
        let report = device.scan();
        assert!(report.volumes_scanned.is_empty(), "{report:?}");
        assert_eq!(report.volumes_skipped.len(), 2, "{report:?}");
        assert_eq!(device.local_files("music").len(), 1);
        assert_eq!(device.local_files("archive").len(), 1);
        assert_eq!(device.root(), root);
    };
    // Drives unplugged, mountpoints gone.
    for volume in ["music", "archive"] {
        let path = device.volume(volume);
        fs::rename(&path, path.with_extension("away")).unwrap();
    }
    assert_kept(&device);
    // Mountpoints still there, but empty.
    for volume in ["music", "archive"] {
        fs::create_dir(device.volume(volume)).unwrap();
    }
    assert_kept(&device);

    let report = device.scan_with(ScanOptions { force_prune: true });
    assert_eq!(report.pruned, 2, "{report:?}");
    assert!(!device.is_offered(&device.asset()));
}

#[test]
fn another_drive_in_the_same_place_is_refused() {
    let device = Device::new();
    let music = device.volume("music");
    audio::write_track(&music.join("a.wav"), 1, "1", "A");
    device.scan();
    let marker = "volume_id = \"0190a000-0000-7000-8000-000000000001\"\n";
    fs::write(music.join(MARKER_FILE), marker).unwrap();
    fs::remove_file(music.join("a.wav")).unwrap();
    for force_prune in [false, true] {
        let report = device.scan_with(ScanOptions { force_prune });
        assert!(report.volumes_skipped[0].reason.contains("another volume"));
    }
    assert_eq!(device.local_files("music").len(), 1);
}

#[test]
fn removed_and_replaced_files_are_no_longer_offered() {
    let mut device = Device::new();
    let music = device.volume("music");
    audio::write_track(&music.join("a.wav"), 1, "1", "A");
    audio::write_track(&music.join("b.wav"), 2, "2", "B");
    audio::write_track(&music.join("c.wav"), 3, "3", "C");
    device.scan();
    let asset = |device: &Device, path: &str| {
        let file = device.with(|s| s.library().local_file("music", path));
        let hash = file.unwrap().blake3;
        device
            .with(|s| s.library().find_asset_by_blake3(&hash))
            .unwrap()
    };
    let (a, b, c) = (
        asset(&device, "a.wav"),
        asset(&device, "b.wav"),
        asset(&device, "c.wav"),
    );
    fs::remove_file(music.join("a.wav")).unwrap();
    fs::rename(music.join("b.wav"), music.join("moved.wav")).unwrap();
    audio::write_track(&music.join("c.wav"), 4, "3", "C (remastered)");
    let report = device.scan();
    assert_eq!((report.pruned, report.added, report.updated), (2, 1, 1));
    assert_eq!(device.paths("music"), ["c.wav", "moved.wav"]);
    assert!(!device.is_offered(&a));
    assert!(device.is_offered(&b));
    assert!(!device.is_offered(&c));
    assert!(device.is_offered(&asset(&device, "c.wav")));

    // Turning advertising off takes effect without hashing files again.
    let volume = device.config.storage.local.get_mut("music").unwrap();
    volume.advertise_to_peers = false;
    assert_eq!(device.scan().unchanged, 2);
    assert!(!device.is_offered(&b));
}

#[test]
fn private_volumes_are_never_offered() {
    let mut device = Device::new();
    device
        .add_volume("player", StorageMode::Managed)
        .advertise_to_peers = false;
    let path = device.volume("player").join("a.wav");
    audio::write_track(&path, 1, "1", "A");
    device.scan();
    assert!(!device.is_offered(&device.asset()));
}

#[test]
fn damaged_files_do_not_stop_the_scan() {
    let device = Device::new();
    let music = device.volume("music");
    fs::write(music.join("bad.flac"), "definitely not flac").unwrap();
    audio::write_track(&music.join("good.wav"), 1, "1", "A");
    let report = device.scan();
    assert_eq!((report.added, report.errors.len()), (1, 1), "{report:?}");
    assert!(report.errors[0].path.ends_with("bad.flac"));
}

#[test]
fn unknown_volumes_are_reported_before_scanning() {
    let device = Device::new();
    let names = ["music".to_string(), "musci".to_string()];
    let result = scan_volumes(&device.storage(), &names, ScanOptions::default());
    assert!(matches!(result, Err(DsotError::BackendNotConfigured(name)) if name == "musci"));
}
