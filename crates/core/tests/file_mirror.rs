//! Filling storages with everything they lack.

#![cfg(test)]

#[cfg(test)]
mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::fake::FakeBackend;
use common::s3::MockS3;
use common::{Device, audio};
use dsot_core::DsotError;
use dsot_core::config::StorageMode;
use dsot_core::files::{
    BlobCache, BoxFuture, FileBackend, MirrorMonitor, MirrorPeer, MirrorReport, StorageHealth,
    mirror_storages, mirror_targets, pending_mirror_count,
};
use dsot_core::model::{AudioAsset, BackendKind};

const TITLES: [&str; 5] = [
    "Amazing Grace",
    "Canada",
    "Candy Girl",
    "Time Is",
    "Tonight",
];

/// Five tracks in `music`, and an empty volume `nas`.
fn library() -> Device {
    let mut device = Device::new();
    device
        .add_volume("nas", StorageMode::Managed)
        .advertise_to_peers = false;
    for (seed, title) in (1..).zip(TITLES) {
        let path = device.volume("music").join(format!("{seed}.wav"));
        audio::write_track(&path, seed, &seed.to_string(), title);
        assert_eq!(device.scan().added, 1);
    }
    device
}

/// From the last one added to the first.
fn latest_first(device: &Device) -> Vec<AudioAsset> {
    let mut assets: Vec<AudioAsset> = device.list();
    assets.sort_by_key(|asset| std::cmp::Reverse(asset.id));
    assets
}

/// Only another device has the files, in the given condition.
fn move_to_peer(device: &mut Device, peer: impl FnOnce(FakeBackend) -> Peer) -> Arc<Peer> {
    let id = "ab".repeat(32);
    device.with(|s| s.library().register_device(&id, "laptop"));
    let mut files = FakeBackend::new(&id, 50);
    for asset in latest_first(device) {
        let copy = &device.with(|s| s.library().local_files_by_blake3(&asset.blake3))[0];
        let path = device.volume("music").join(&copy.rel_path);
        files = files.with(&asset.blake3, &fs::read(path).unwrap());
        device.with(|s| {
            let hash = &asset.blake3;
            let mut library = s.library();
            library.register_location(asset.id, BackendKind::Peer, &id, hash)
        });
    }
    device.config.storage.local.remove("music");
    Arc::new(peer(files))
}

/// Another device that can go away.
#[derive(Debug)]
struct Peer {
    files: FakeBackend,
    /// Drops the connection after this many downloads.
    lasts: usize,
}

impl FileBackend for Peer {
    fn kind(&self) -> BackendKind {
        BackendKind::Peer
    }
    fn name(&self) -> &str {
        self.files.name()
    }
    fn priority(&self) -> u16 {
        self.files.priority()
    }
    fn mode(&self) -> StorageMode {
        StorageMode::ReadOnly
    }
    fn health(&self) -> BoxFuture<'_, StorageHealth> {
        self.files.health()
    }
    fn exists<'a>(&'a self, locator: &'a str) -> BoxFuture<'a, dsot_core::Result<bool>> {
        self.files.exists(locator)
    }
    fn download_to_cache<'a>(
        &'a self,
        asset: &'a AudioAsset,
        locator: &'a str,
        cache: &'a BlobCache,
    ) -> BoxFuture<'a, dsot_core::Result<PathBuf>> {
        Box::pin(async move {
            let result = self.files.download_to_cache(asset, locator, cache).await;
            if self.files.downloads() > self.lasts {
                return Err(DsotError::Network("connection lost".into()));
            }
            result
        })
    }
    fn upload_from_path<'a>(
        &'a self,
        _: &'a AudioAsset,
        _: &'a Path,
    ) -> BoxFuture<'a, dsot_core::Result<String>> {
        unreachable!()
    }
    fn delete<'a>(&'a self, _: &'a str) -> BoxFuture<'a, dsot_core::Result<()>> {
        unreachable!()
    }
}

async fn mirror(device: &Device, peer: Option<&Arc<Peer>>, target: &str) -> MirrorReport {
    let storage = device.storage();
    let peers = peer.into_iter().map(|peer| MirrorPeer {
        name: "laptop".into(),
        files: peer.clone(),
    });
    let monitor = MirrorMonitor::default();
    let targets = mirror_targets(storage.config(), Some(target)).unwrap();
    let report = mirror_storages(&storage, peers.collect(), &targets, &monitor).await;
    let status = monitor.status();
    assert!(!status.active && status.last_run_ms.is_some());
    report.unwrap()
}

fn pending(device: &Device, target: &str) -> usize {
    let storage = device.storage();
    device.with(|s| pending_mirror_count(&s.library(), &storage, target))
}

fn cached(device: &Device) -> usize {
    device.storage().cache().status().unwrap().files
}

#[tokio::test]
async fn a_volume_gets_everything_once() {
    let device = library();
    assert_eq!(pending(&device, "nas"), 5);
    let report = mirror(&device, None, "nas").await;
    assert_eq!((report.completed, report.errors), (5, vec![]));
    assert_eq!(pending(&device, "nas"), 0);
    let paths = device.paths("nas");
    assert_eq!(paths[0], "Low/Trust/1-01 - Amazing Grace.wav");
    assert_eq!(mirror(&device, None, "nas").await.completed, 0);
    assert_eq!(device.paths("nas"), paths);
}

#[tokio::test]
async fn the_latest_files_come_first() {
    let mut device = library();
    let server = MockS3::start().await;
    let cloud = server.config();
    device.config.storage.s3.insert("cloud".into(), cloud);
    let report = mirror(&device, None, "cloud").await;
    assert_eq!((report.completed, report.errors), (5, vec![]));
    let requests = server.requests().into_iter();
    let uploaded: Vec<_> = requests.filter(|r| r.method == "PUT").collect();
    for (request, asset) in uploaded.iter().zip(latest_first(&device)) {
        assert!(request.path.ends_with(&asset.blake3));
    }
    assert_eq!(pending(&device, "cloud"), 0);
    assert_eq!(mirror(&device, None, "cloud").await.completed, 0);
    assert_eq!(server.count("PUT"), 5);
}

#[tokio::test]
async fn downloads_do_not_stay_in_the_cache() {
    let mut device = library();
    let peer = move_to_peer(&mut device, |files| Peer { files, lasts: 99 });
    let pinned = latest_first(&device)[1].id;
    device.with(|s| s.library().pin_asset(pinned));
    device.config.storage.mirror_max_concurrent = 4;
    let report = mirror(&device, Some(&peer), "nas").await;
    assert_eq!((report.completed, report.skipped), (5, 0));
    assert!(report.bytes_transferred > 5 * 1600);
    assert_eq!(cached(&device), 1, "only the pinned file");
    for file in device.local_files("nas") {
        let content = fs::read(device.volume("nas").join(&file.rel_path)).unwrap();
        assert_eq!(peer.files.blobs.lock().unwrap()[&file.blake3], content);
    }
}

#[tokio::test]
async fn a_lost_device_is_left_alone_and_others_take_over() {
    let mut device = library();
    let peer = move_to_peer(&mut device, |files| Peer { files, lasts: 2 });
    let server = MockS3::start().await;
    let cloud = server.config();
    device.config.storage.s3.insert("cloud".into(), cloud);
    // The third and fourth file are in the cloud as well.
    for asset in &latest_first(&device)[2..4] {
        let key = format!("{}/{}", &asset.blake3[..2], asset.blake3);
        let content = peer.files.blobs.lock().unwrap()[&asset.blake3].clone();
        server.put(&key, &content);
        device.with(|s| {
            let mut library = s.library();
            library.register_location(asset.id, BackendKind::S3, "cloud", &key)
        });
    }
    let report = mirror(&device, Some(&peer), "nas").await;
    assert_eq!((report.completed, report.skipped), (4, 1));
    assert_eq!(report.failed_peers, ["laptop"]);
    assert_eq!(peer.files.downloads(), 3, "not asked again");
    assert_eq!(pending(&device, "nas"), 1);

    // It is back, so the next sweep only has to get the rest.
    let back = Arc::new(Peer {
        files: FakeBackend {
            blobs: std::mem::take(&mut *peer.files.blobs.lock().unwrap()).into(),
            ..FakeBackend::new(&peer.files.name, 50)
        },
        lasts: 99,
    });
    let report = mirror(&device, Some(&back), "nas").await;
    assert_eq!((report.completed, back.files.downloads()), (1, 1));
}

#[tokio::test]
async fn an_offline_device_is_not_an_error() {
    let mut device = library();
    let peer = move_to_peer(&mut device, |mut files| {
        files.health = StorageHealth::unavailable("offline");
        Peer { files, lasts: 0 }
    });
    let report = mirror(&device, Some(&peer), "nas").await;
    assert_eq!((report.completed, report.skipped), (0, 5));
    assert_eq!(report.failed_peers, ["laptop"]);
    assert_eq!((report.errors, peer.files.downloads()), (vec![], 0));
}

#[tokio::test]
async fn damaged_downloads_leave_nothing_behind() {
    let mut device = library();
    let peer = move_to_peer(&mut device, |files| Peer { files, lasts: 99 });
    for content in peer.files.blobs.lock().unwrap().values_mut() {
        content[100] ^= 1;
    }
    let report = mirror(&device, Some(&peer), "nas").await;
    assert_eq!((report.completed, report.skipped), (0, 5));
    assert!(device.paths("nas").is_empty());
    assert_eq!(cached(&device), 0);
    let partial = device.data_dir().join("blobs/.tmp");
    assert_eq!(fs::read_dir(partial).unwrap().count(), 0);
}

#[tokio::test]
async fn other_versions_and_unreachable_places_do_not_count() {
    let mut device = library();
    let server = MockS3::start().await;
    let cloud = server.config();
    device.config.storage.s3.insert("cloud".into(), cloud);
    let asset = latest_first(&device).remove(0);
    let old = format!("ab/{}", "ab".repeat(32));
    device.with(|s| {
        let mut library = s.library();
        library.register_location(asset.id, BackendKind::S3, "cloud", &old)
    });
    assert_eq!(
        pending(&device, "cloud"),
        5,
        "the bucket has an old version"
    );
    device.with(|s| s.library().delete::<AudioAsset>(asset.id));
    assert_eq!(pending(&device, "cloud"), 4);
    device.config.storage.local.remove("music");
    assert_eq!(pending(&device, "cloud"), 0, "nothing can provide them");
}

#[tokio::test]
async fn only_managed_storages_can_be_filled() {
    let mut device = library();
    device.add_volume("archive", StorageMode::ReadOnly);
    let storage = device.storage();
    let error = |name| mirror_targets(storage.config(), Some(name)).unwrap_err();
    assert!(matches!(error("archive"), DsotError::StorageReadOnly(_)));
    assert!(matches!(error("usb"), DsotError::BackendNotConfigured(_)));
    assert!(mirror_targets(storage.config(), None).unwrap().is_empty());

    // Nor can it be done by going around that check.
    let targets = ["archive".to_string()];
    let report = mirror_storages(&storage, vec![], &targets, &MirrorMonitor::default()).await;
    assert_eq!(report.unwrap().errors[0].item, "archive");
    assert_eq!(fs::read_dir(device.volume("archive")).unwrap().count(), 0);
}

#[tokio::test]
async fn unavailable_and_broken_storages_are_reported() {
    let mut device = library();
    let server = MockS3::start().await;
    let cloud = server.config();
    device.config.storage.s3.insert("cloud".into(), cloud);
    fs::remove_dir_all(device.volume("nas")).unwrap();
    let report = mirror(&device, None, "nas").await;
    assert_eq!((report.completed, report.errors.len()), (0, 1));
    assert!(!device.volume("nas").exists(), "it may not be mounted");

    // Rejects everything, like a bucket without write access.
    server.fail_with(Some(403));
    let report = mirror(&device, None, "cloud").await;
    assert_eq!(report.completed, 0);
    let items: Vec<_> = report.errors.iter().map(|e| e.item.as_str()).collect();
    assert_eq!(items.len(), 4, "gives up after three files: {items:?}");
    assert_eq!(items[3], "cloud");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_speed_is_limited_in_both_directions() {
    let mut device = library();
    let server = MockS3::start().await;
    let cloud = server.config();
    device.config.storage.s3.insert("cloud".into(), cloud);
    let sizes = latest_first(&device).into_iter().map(|a| a.byte_size);
    let total: u64 = sizes.sum();
    device.config.storage.mirror_max_bytes_per_sec = total;
    device.config.storage.mirror_max_concurrent = 3;
    // About a second each, except for the last file, which nothing waits for.
    let expected = Duration::from_millis(500)..Duration::from_secs(10);
    let start = Instant::now();
    assert_eq!(mirror(&device, None, "cloud").await.completed, 5);
    let upload = start.elapsed();
    assert!(expected.contains(&upload), "{upload:?}");

    device.config.storage.local.remove("music");
    let start = Instant::now();
    assert_eq!(mirror(&device, None, "nas").await.completed, 5);
    let download = start.elapsed();
    assert!(expected.contains(&download), "{download:?}");
}
