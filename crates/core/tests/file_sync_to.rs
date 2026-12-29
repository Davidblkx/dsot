//! Mirroring to managed volumes and buckets.

#![cfg(test)]

#[cfg(test)]
mod common;

use std::fs;
use std::sync::Arc;

use common::fake::FakeBackend;
use common::s3::MockS3;
use common::{Device, audio};
use dsot_core::DsotError;
use dsot_core::config::StorageMode;
use dsot_core::files::{
    AssetSelector, FileBackend, FileFetcher, LocalVolumeBackend, MARKER_FILE, S3Backend,
    StorageHealth, SyncToOptions, SyncToReport, remove_copy, sync_to_storage, upload_asset,
};
use dsot_core::model::{Artist, AudioAsset, BackendKind, EntityId, Release};

/// Three tracks of Low and one of another artist in `music`, and an empty
/// `player`.
fn library() -> Device {
    let mut device = Device::new();
    device
        .add_volume("player", StorageMode::Managed)
        .advertise_to_peers = false;
    let music = device.volume("music");
    for (number, title) in [(1, "Amazing Grace"), (2, "Canada"), (3, "Candy Girl")] {
        let path = music.join(format!("{number}.wav"));
        audio::write_track(&path, number, &number.to_string(), title);
    }
    let tags = [
        (lofty::tag::ItemKey::TrackTitle, "Autobahn"),
        (lofty::tag::ItemKey::TrackArtist, "Kraftwerk"),
        (lofty::tag::ItemKey::AlbumTitle, "Autobahn"),
    ];
    audio::write(&music.join("k.wav"), &audio::wav(9), &tags);
    assert_eq!(device.scan().added, 4);
    device
}

fn volume(device: &Device, name: &str) -> LocalVolumeBackend {
    LocalVolumeBackend::new(device.storage(), name).unwrap()
}

fn fetcher(device: &Device) -> FileFetcher {
    FileFetcher::new(device.storage(), Vec::new())
}

fn artist(device: &Device, name: &str) -> EntityId {
    let artists: Vec<Artist> = device.list();
    artists.iter().find(|a| a.name == name).unwrap().id
}

async fn mirror(
    device: &Device,
    target: &dyn FileBackend,
    selector: AssetSelector,
    delete_orphans: bool,
) -> SyncToReport {
    let options = SyncToOptions {
        selector,
        delete_orphans,
    };
    let report = sync_to_storage(&fetcher(device), target, options).await;
    let report = report.unwrap();
    assert!(report.errors.is_empty(), "{report:?}");
    report
}

#[tokio::test]
async fn a_player_mirrors_the_selection() {
    let device = library();
    let player = volume(&device, "player");
    let report = mirror(&device, &player, AssetSelector::All, false).await;
    assert_eq!((report.copied, report.already_present), (4, 0));
    let all = [
        "Kraftwerk/Autobahn/1-01 - Autobahn.wav",
        "Low/Trust/1-01 - Amazing Grace.wav",
        "Low/Trust/1-02 - Canada.wav",
        "Low/Trust/1-03 - Candy Girl.wav",
    ];
    assert_eq!(device.paths("player"), all);
    assert!(device.volume("player").join(MARKER_FILE).exists());
    let root = device.root();
    let report = mirror(&device, &player, AssetSelector::All, true).await;
    assert_eq!((report.copied, report.already_present), (0, 4));
    assert_eq!(report.deleted, 0);
    assert_eq!(device.root(), root, "nothing to sync");

    let kraftwerk = AssetSelector::Artist(artist(&device, "Kraftwerk"));
    mirror(&device, &player, kraftwerk, false).await;
    assert_eq!(device.paths("player").len(), 4);
    let report = mirror(&device, &player, kraftwerk, true).await;
    assert_eq!((report.deleted, report.already_present), (3, 1));
    assert_eq!(device.paths("player"), all[..1]);
    assert!(!device.volume("player").join("Low").exists());
    assert_eq!(device.paths("music").len(), 4);

    // A file deleted by hand is copied again.
    fs::remove_file(device.volume("player").join(all[0])).unwrap();
    assert_eq!(mirror(&device, &player, kraftwerk, false).await.copied, 1);

    let releases: Vec<Release> = device.list();
    let trust = releases.iter().find(|r| r.title == "Trust").unwrap().id;
    let report = mirror(&device, &player, AssetSelector::Release(trust), true).await;
    assert_eq!((report.copied, report.deleted), (3, 1));
    let pinned = device.local_files("music")[0].blake3.clone();
    device.with(|s| {
        let asset = s.library().find_asset_by_blake3(&pinned)?.unwrap();
        s.library().pin_asset(asset.id)
    });
    mirror(&device, &player, AssetSelector::Pinned, true).await;
    let files = device.local_files("player");
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].blake3, pinned);
}

#[tokio::test]
async fn the_last_copy_is_kept() {
    let device = library();
    let player = volume(&device, "player");
    mirror(&device, &player, AssetSelector::All, false).await;
    fs::remove_file(device.volume("music").join("1.wav")).unwrap();
    device.scan();
    let kraftwerk = AssetSelector::Artist(artist(&device, "Kraftwerk"));
    let report = mirror(&device, &player, kraftwerk, true).await;
    assert_eq!((report.deleted, report.kept_last_copies), (2, 1));
    let grace = "Low/Trust/1-01 - Amazing Grace.wav";
    assert!(device.paths("player").contains(&grace.to_string()));

    // Unless its asset was deleted on purpose.
    let hash = device.with(|s| s.library().local_file("player", grace));
    let hash = hash.unwrap().blake3;
    device.with(|s| {
        let asset = s.library().find_asset_by_blake3(&hash)?.unwrap();
        s.library().delete::<AudioAsset>(asset.id)
    });
    let report = mirror(&device, &player, kraftwerk, true).await;
    assert_eq!((report.deleted, report.kept_last_copies), (1, 0));
}

#[tokio::test]
async fn a_bucket_mirrors_the_selection() {
    let device = library();
    let server = MockS3::start().await;
    let cloud = S3Backend::new("cloud", server.config()).unwrap();
    let report = mirror(&device, &cloud, AssetSelector::All, false).await;
    assert_eq!(report.copied, 4);
    let locations = |device: &Device| {
        let locations = device.with(|s| s.library().locations_in(&BackendKind::S3, "cloud"));
        let mut keys: Vec<_> = locations.into_iter().map(|l| l.locator).collect();
        keys.sort();
        keys
    };
    assert_eq!(server.keys().len(), 4);
    assert_eq!(locations(&device), server.keys());
    let report = mirror(&device, &cloud, AssetSelector::All, false).await;
    assert_eq!((report.already_present, server.count("PUT")), (4, 4));

    let kraftwerk = AssetSelector::Artist(artist(&device, "Kraftwerk"));
    let report = mirror(&device, &cloud, kraftwerk, true).await;
    assert_eq!((report.deleted, server.keys().len()), (3, 1));
    assert_eq!(locations(&device), server.keys());
}

#[tokio::test]
async fn single_copies_are_added_and_removed() {
    let device = library();
    let server = MockS3::start().await;
    let cloud = S3Backend::new("cloud", server.config()).unwrap();
    let player = volume(&device, "player");
    let asset = device.list::<AudioAsset>().remove(0);
    let key = upload_asset(&fetcher(&device), &cloud, asset.id).await;
    assert_eq!(server.keys(), [key.unwrap()]);

    // The player gets its copy from the cloud when the original is gone.
    fs::remove_dir_all(device.volume("music")).unwrap();
    let cloud: Arc<dyn FileBackend> = Arc::new(cloud);
    let fetcher = FileFetcher::new(device.storage(), vec![cloud.clone()]);
    upload_asset(&fetcher, &player, asset.id).await.unwrap();
    assert_eq!(device.paths("player").len(), 1);

    remove_copy(&device.storage(), &*cloud, asset.id)
        .await
        .unwrap();
    assert!(server.keys().is_empty());
    remove_copy(&device.storage(), &player, asset.id)
        .await
        .unwrap();
    assert!(device.paths("player").is_empty());
    let again = remove_copy(&device.storage(), &player, asset.id).await;
    assert!(again.unwrap_err().to_string().contains("has no copy"));
    assert_eq!(device.list::<AudioAsset>().len(), 4);
}

#[tokio::test]
async fn missing_sources_do_not_stop_a_mirror() {
    let device = library();
    fs::remove_file(device.volume("music").join("1.wav")).unwrap();
    let player = volume(&device, "player");
    let report = mirror(&device, &player, AssetSelector::All, false).await;
    assert_eq!((report.copied, report.skipped_unavailable.len()), (3, 1));
}

#[tokio::test]
async fn read_only_and_unavailable_targets_are_refused() {
    let mut device = library();
    device.add_volume("archive", StorageMode::ReadOnly);
    let asset = device.list::<AudioAsset>().remove(0).id;
    let offline = FakeBackend {
        health: StorageHealth::unavailable("offline"),
        ..FakeBackend::new("bucket", 1)
    };
    let read_only = FakeBackend {
        mode: StorageMode::ReadOnly,
        ..FakeBackend::new("bucket", 1)
    };
    fs::remove_dir_all(device.volume("player")).unwrap();
    let targets: [(Box<dyn FileBackend>, bool); 4] = [
        (Box::new(volume(&device, "archive")), true),
        (Box::new(read_only), true),
        (Box::new(volume(&device, "player")), false),
        (Box::new(offline), false),
    ];
    let options = SyncToOptions {
        selector: AssetSelector::All,
        delete_orphans: true,
    };
    let fetcher = fetcher(&device);
    for (target, is_read_only) in &targets {
        let target = &**target;
        for result in [
            upload_asset(&fetcher, target, asset).await.map(|_| ()),
            remove_copy(&device.storage(), target, asset).await,
            sync_to_storage(&fetcher, target, options).await.map(|_| ()),
        ] {
            match result {
                Err(DsotError::StorageReadOnly(_)) => assert!(is_read_only),
                Err(DsotError::StorageUnavailable { .. }) => assert!(!is_read_only),
                other => panic!("{other:?}"),
            }
        }
    }
    assert_eq!(fs::read_dir(device.volume("archive")).unwrap().count(), 0);
}
