//! Writing catalog metadata into the files of managed volumes.

#![cfg(test)]

#[cfg(test)]
mod common;

use std::fs;
use std::path::Path;
use std::sync::Arc;

use common::s3::MockS3;
use common::{Device, audio};
use dsot_core::DsotError;
use dsot_core::config::StorageMode;
use dsot_core::files::{
    AssetSelector, AudioProbe, CanonicalTags, FileFetcher, S3Backend, SyncToOptions, SyncToReport,
    TagWriteOptions, TagWriteStatus, sync_to_storage, upload_asset, write_asset_tags,
    write_release_tags, write_tags_to_file, write_volume_tags,
};
use dsot_core::model::{
    Artist, AudioAsset, BackendKind, EntityId, Recording, Release, ReleaseGroup, Track,
};
use lofty::config::WriteOptions;
use lofty::file::TaggedFileExt;
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::tag::{ItemKey, TagExt};

fn mbid<T: std::str::FromStr<Err: std::fmt::Debug>>(digit: u8) -> Option<T> {
    let d = digit.to_string();
    let part = |n| d.repeat(n);
    let text = format!(
        "{}-{}-4{}-8{}-{}",
        part(8),
        part(4),
        part(3),
        part(3),
        part(12)
    );
    Some(text.parse().unwrap())
}

fn canonical() -> CanonicalTags {
    CanonicalTags {
        title: Some("Canadá".into()),
        artist: Some("Low".into()),
        fallback_artist: None,
        album_artist: Some("Low & Friends".into()),
        album: Some("Trust".into()),
        track_number: Some(2),
        track_total: Some(13),
        disc_number: Some(1),
        disc_total: Some(2),
        release_date: Some("2002-09-24".into()),
        isrc: Some("USSUB0200001".into()),
        barcode: Some("0036172104222".into()),
        label: Some("Kranky".into()),
        recording_mbid: mbid(1),
        track_mbid: mbid(2),
        release_mbid: mbid(3),
        release_group_mbid: mbid(4),
        artist_mbid: mbid(5),
        album_artist_mbid: mbid(6),
    }
}

fn assert_written(path: &Path, tags: &CanonicalTags) {
    let found = AudioProbe::read(path).unwrap().tags;
    let read = CanonicalTags {
        title: found.title,
        artist: found.artist,
        fallback_artist: None,
        album_artist: found.album_artist,
        album: found.album,
        track_number: found.track,
        track_total: found.track_total,
        disc_number: found.disc,
        disc_total: found.disc_total,
        release_date: found.date,
        isrc: found.isrc,
        barcode: found.barcode,
        label: found.label,
        recording_mbid: found.recording_mbid,
        track_mbid: found.track_mbid,
        release_mbid: found.release_mbid,
        release_group_mbid: found.release_group_mbid,
        artist_mbid: found.artist_mbid,
        album_artist_mbid: found.album_artist_mbid,
    };
    assert_eq!(read, *tags, "{}", path.display());
}

#[test]
fn every_tag_can_be_read_back_and_nothing_else_is_lost() {
    let dir = tempfile::tempdir().unwrap();
    let old = [
        (ItemKey::TrackTitle, "wrong"),
        (ItemKey::Composer, "Someone"),
        (ItemKey::Publisher, "Old label"),
    ];
    for (name, content) in [
        ("a.flac", audio::flac(1)),
        ("a.mp3", audio::mp3(20)),
        ("a.wav", audio::wav(1)),
    ] {
        let path = dir.path().join(name);
        audio::write(&path, &content, &old);
        let mut file = lofty::read_from_path(&path).unwrap();
        let tag = file.primary_tag_mut().unwrap();
        let picture = Picture::unchecked(b"\x89PNG cover".to_vec())
            .pic_type(PictureType::CoverFront)
            .mime_type(MimeType::Png)
            .build();
        tag.push_picture(picture);
        tag.save_to_path(&path, WriteOptions::default()).unwrap();
        let twin = dir.path().join(format!("twin-{name}"));
        fs::copy(&path, &twin).unwrap();
        let before = AudioProbe::read(&path).unwrap().asset;

        let (blake3, size) = write_tags_to_file(&path, &canonical()).unwrap().unwrap();
        assert_written(&path, &canonical());
        let after = AudioProbe::read(&path).unwrap().asset;
        assert_eq!((&after.blake3, after.byte_size), (&blake3, size));
        assert_eq!(after.duration_ms, before.duration_ms);
        let file = lofty::read_from_path(&path).unwrap();
        let tag = file.primary_tag().unwrap();
        assert_eq!(tag.get_string(ItemKey::Composer), Some("Someone"));
        assert_eq!(tag.pictures().len(), 1);

        assert_eq!(write_tags_to_file(&path, &canonical()).unwrap(), None);
        let same = write_tags_to_file(&twin, &canonical()).unwrap().unwrap();
        assert_eq!(same.0, blake3, "the same input gives the same file");
    }
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 6, "no leftovers");
}

#[test]
fn a_failed_write_leaves_the_file_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.flac");
    fs::write(&path, "not audio at all").unwrap();
    assert!(write_tags_to_file(&path, &canonical()).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"not audio at all");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

/// One indexed track, whose release then got a date and a new name.
fn device() -> (Device, AudioAsset) {
    let device = Device::new();
    let path = device.volume("music").join("canada.wav");
    audio::write_track(&path, 1, "2", "Canada");
    device.scan();
    let mut release: Release = device.list().remove(0);
    release.title = "Trust (Remastered)".into();
    release.release_date = Some("2002-09-24".into());
    device.put(&release);
    let asset = device.asset();
    (device, asset)
}

fn write(device: &Device, id: EntityId, force: bool) -> dsot_core::Result<TagWriteStatus> {
    let options = TagWriteOptions {
        force,
        ..Default::default()
    };
    write_asset_tags(&device.storage(), id, &options).map(|report| report.status)
}

#[test]
fn the_asset_follows_its_file() {
    let (device, before) = device();
    device.with(|s| s.library().pin_asset(before.id));
    let path = device.volume("music").join("canada.wav");
    let status = write(&device, before.id, false).unwrap();
    assert_eq!(status, TagWriteStatus::Updated);

    let content = fs::read(&path).unwrap();
    let blake3 = blake3::hash(&content).to_hex().to_string();
    let after = device.asset();
    assert_ne!(after.blake3, before.blake3);
    let expected = AudioAsset {
        blake3: blake3.clone(),
        byte_size: content.len() as u64,
        ..before
    };
    assert_eq!(after, expected);
    let locations = device.with(|s| s.library().locations_of(after.id));
    assert_eq!(locations.len(), 1);
    assert_eq!(locations[0].locator, blake3);
    assert!(device.is_offered(&after));
    assert!(device.with(|s| s.library().is_content_pinned(&blake3)));

    let tags = AudioProbe::read(&path).unwrap().tags;
    assert_eq!(tags.album.as_deref(), Some("Trust (Remastered)"));
    assert_eq!(tags.date.as_deref(), Some("2002-09-24"));
    assert_eq!((tags.track_total, tags.disc_total), (Some(1), Some(1)));

    let report = device.scan();
    assert_eq!((report.unchanged, report.updated), (1, 0));
    let root = device.root();
    let status = write(&device, after.id, false).unwrap();
    assert_eq!(status, TagWriteStatus::Unchanged);
    assert_eq!(device.root(), root);
}

#[test]
fn credited_artists_are_not_replaced_by_the_album_artist() {
    let device = Device::new();
    let path = device.volume("music").join("a.wav");
    let tags = [
        (ItemKey::TrackTitle, "Duet"),
        (ItemKey::TrackArtist, "Low feat. Someone"),
        (ItemKey::AlbumArtist, "Low"),
        (ItemKey::AlbumTitle, "Trust"),
    ];
    audio::write(&path, &audio::wav(1), &tags);
    device.scan();
    write(&device, device.asset().id, false).unwrap();
    let artist = || AudioProbe::read(&path).unwrap().tags.artist;
    assert_eq!(artist().as_deref(), Some("Low feat. Someone"));

    // Unless the catalog knows better.
    let mut recording: Recording = device.list().remove(0);
    recording.artist_id = Some(device.list::<Artist>()[0].id);
    device.put(&recording);
    write(&device, device.asset().id, false).unwrap();
    assert_eq!(artist().as_deref(), Some("Low"));
}

#[test]
fn protected_volumes_are_refused() {
    let (mut device, asset) = device();
    let path = device.volume("music").join("canada.wav");
    let content = fs::read(&path).unwrap();
    let volume = |device: &mut Device, mode, no_metadata| {
        let volume = device.config.storage.local.get_mut("music").unwrap();
        (volume.mode, volume.no_metadata) = (mode, no_metadata);
    };
    let target = TagWriteOptions {
        target_volume: Some("music".into()),
        force: true,
        ..Default::default()
    };
    volume(&mut device, StorageMode::ReadOnly, false);
    for result in [
        write(&device, asset.id, true),
        write_asset_tags(&device.storage(), asset.id, &target).map(|r| r.status),
    ] {
        assert!(matches!(result, Err(DsotError::StorageReadOnly(_))));
    }
    let result = write_volume_tags(&device.storage(), "music", true);
    assert!(matches!(result, Err(DsotError::StorageReadOnly(_))));

    volume(&mut device, StorageMode::Managed, true);
    for result in [
        write(&device, asset.id, true),
        write_asset_tags(&device.storage(), asset.id, &target).map(|r| r.status),
    ] {
        assert!(matches!(result, Err(DsotError::StorageNoMetadata(_))));
    }
    assert_eq!(fs::read(&path).unwrap(), content);

    // Files that changed or are gone are not touched either.
    volume(&mut device, StorageMode::Managed, false);
    fs::write(&path, audio::wav(7)).unwrap();
    assert!(write(&device, asset.id, false).is_err());
    assert_eq!(fs::read(&path).unwrap(), audio::wav(7));
    fs::remove_file(&path).unwrap();
    assert!(matches!(
        write(&device, asset.id, false),
        Err(DsotError::StorageUnavailable { .. })
    ));
    device.scan();
    assert_eq!(
        write(&device, asset.id, false).unwrap(),
        TagWriteStatus::SkippedNotLocal
    );
}

#[tokio::test]
async fn copies_in_the_cloud_protect_a_file() {
    let (mut device, before) = device();
    let server = MockS3::start().await;
    let config = server.config();
    device.config.storage.s3.insert("b2".into(), config.clone());
    let bucket = Arc::new(S3Backend::new("b2", config).unwrap());
    let fetcher = FileFetcher::new(device.storage(), vec![bucket.clone()]);
    upload_asset(&fetcher, &*bucket, before.id).await.unwrap();
    let old_key = server.keys().remove(0);

    let status = write(&device, before.id, false).unwrap();
    assert_eq!(status, TagWriteStatus::SkippedNoMetadata);
    assert_eq!(device.asset().blake3, before.blake3);
    let summary = write_volume_tags(&device.storage(), "music", false).unwrap();
    assert_eq!((summary.skipped_no_metadata, summary.updated), (1, 0));
    // One that this device knows nothing about counts as protected.
    let known = device.config.storage.s3.remove("b2").unwrap();
    let status = write(&device, before.id, false).unwrap();
    assert_eq!(status, TagWriteStatus::SkippedNoMetadata);
    device.config.storage.s3.insert("b2".into(), known);

    assert_eq!(
        write(&device, before.id, true).unwrap(),
        TagWriteStatus::Updated
    );
    let after = device.asset();
    // The old version in the bucket is not mistaken for the new one.
    fs::remove_file(device.volume("music").join("canada.wav")).unwrap();
    let fetched = fetcher.fetch(&after).await;
    assert!(
        matches!(fetched, Err(DsotError::BlobNotAvailable { .. })),
        "{fetched:?}"
    );
    let sync = async |fetcher: &FileFetcher| -> SyncToReport {
        let options = SyncToOptions {
            selector: AssetSelector::All,
            delete_orphans: true,
        };
        sync_to_storage(fetcher, &*bucket, options).await.unwrap()
    };
    // It is the only version left, so it stays until there is another.
    let report = sync(&fetcher).await;
    assert_eq!((report.copied, report.deleted), (0, 0));
    assert_eq!(server.keys(), std::slice::from_ref(&old_key));

    audio::write_track(
        &device.volume("music").join("canada.wav"),
        1,
        "2",
        "Another file",
    );
    device.scan();
    let old = device
        .with(|s| s.library().get::<AudioAsset>(after.id))
        .unwrap();
    device.with(|s| s.library().delete::<AudioAsset>(old.id));
    let report = sync(&fetcher).await;
    assert_eq!((report.copied, report.deleted), (1, 1));
    assert!(!server.keys().contains(&old_key));
}

#[tokio::test]
async fn a_forced_update_is_replaced_in_the_cloud_by_the_next_sync() {
    let (mut device, asset) = device();
    let server = MockS3::start().await;
    let config = server.config();
    device.config.storage.s3.insert("b2".into(), config.clone());
    let bucket = Arc::new(S3Backend::new("b2", config).unwrap());
    let fetcher = FileFetcher::new(device.storage(), vec![bucket.clone()]);
    upload_asset(&fetcher, &*bucket, asset.id).await.unwrap();
    write(&device, asset.id, true).unwrap();
    let options = SyncToOptions {
        selector: AssetSelector::All,
        delete_orphans: true,
    };
    let report = sync_to_storage(&fetcher, &*bucket, options).await.unwrap();
    assert_eq!((report.copied, report.deleted), (1, 1));
    let key = bucket.object_key(&device.asset().blake3).unwrap();
    assert_eq!(server.keys(), [key]);
}

#[test]
fn other_copies_of_the_old_version_stay_known() {
    let (mut device, asset) = device();
    let archive = device.add_volume("archive", StorageMode::ReadOnly).clone();
    let source = device.volume("music").join("canada.wav");
    fs::copy(&source, archive.path.join("copy.wav")).unwrap();
    device.scan();
    device.with(|s| {
        let mut library = s.library();
        library.register_location(asset.id, BackendKind::Peer, "laptop", &asset.blake3)
    });
    write(&device, asset.id, false).unwrap();
    let assets: Vec<AudioAsset> = device.list();
    assert_eq!(assets.len(), 2);
    let old = assets.iter().find(|a| a.id != asset.id).unwrap();
    assert_eq!(
        (&old.blake3, old.recording_id),
        (&asset.blake3, asset.recording_id)
    );
    let holders = |id| {
        let locations = device.with(|s| s.library().locations_of(id)).into_iter();
        let mut holders: Vec<_> = locations.map(|l| l.backend_ref).collect();
        holders.sort_by_key(|name| name != "laptop");
        holders
    };
    assert_eq!(holders(old.id), ["laptop".to_string(), device.id()]);
    assert_eq!(holders(asset.id), [device.id()]);
    assert_eq!(device.scan().unchanged, 2);
}

#[test]
fn files_left_behind_by_another_device_are_indexed_again() {
    let (device, asset) = device();
    // What arrives here when another device wrote tags before it knew that
    // this one has a copy.
    device.put(&AudioAsset {
        blake3: "ab".repeat(32),
        ..asset.clone()
    });
    assert_eq!(device.scan().updated, 1);
    let find = || device.with(|s| s.library().find_asset_by_blake3(&asset.blake3));
    let again = find().unwrap();
    assert_ne!(again.id, asset.id);
    assert!(device.is_offered(&again));
    assert_eq!(device.scan().unchanged, 1);

    // Deleting an asset still means that scanning does not bring it back.
    device.with(|s| s.library().delete::<AudioAsset>(again.id));
    assert_eq!(device.scan().unchanged, 1);
    assert_eq!(find(), None);
}

#[test]
fn albums_and_volumes_are_written_at_once() {
    let device = Device::new();
    let music = device.volume("music");
    audio::write_track(&music.join("a.wav"), 1, "1", "Amazing Grace");
    audio::write_track(&music.join("b.wav"), 2, "2", "Canada");
    audio::write(&music.join("untagged.wav"), &audio::wav(3), &[]);
    device.scan();
    // The recordings are also on a compilation, which was added later.
    let artist = Artist::new("Various Artists");
    let group = ReleaseGroup::new(artist.id, "Hits");
    let hits = Release::new(group.id, "Hits");
    device.put(&artist);
    device.put(&group);
    device.put(&hits);
    for (n, recording) in (7..).zip(device.list::<Recording>()) {
        device.put(&Track::new(hits.id, recording.id, n, recording.title));
    }
    let album = |name: &str| AudioProbe::read(&music.join(name)).unwrap().tags.album;
    let storage = device.storage();
    let summary = write_volume_tags(&storage, "music", false).unwrap();
    assert_eq!((summary.updated, summary.skipped_unidentified), (2, 1));
    assert!(summary.errors.is_empty());
    assert_eq!(album("a.wav").as_deref(), Some("Trust"));
    let summary = write_release_tags(&storage, hits.id, false).unwrap();
    assert_eq!(summary.updated, 2);
    assert_eq!(album("a.wav").as_deref(), Some("Hits"));
    assert!(write_release_tags(&storage, EntityId::new(), false).is_err());
    let kinds = device.list::<dsot_core::model::FileLocation>();
    assert!(kinds.iter().all(|l| l.backend_kind == BackendKind::Peer));
}
