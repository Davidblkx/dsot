//! Download cache, managed volumes, remapping and priority resolution.

#![cfg(test)]

#[cfg(test)]
mod common;

use std::fs;
use std::path::Path;
use std::sync::Arc;

use common::fake::FakeBackend;
use common::{Device, audio};
use dsot_core::DsotError;
use dsot_core::config::{CACHE_VOLUME, StorageMode};
use dsot_core::files::{
    FileBackend, FileFetcher, LocalVolumeBackend, MARKER_FILE, StorageHealth, remap_local_volume,
};
use dsot_core::model::{AudioAsset, AudioCodec, BackendKind};

/// Metadata of a file no local storage has.
fn remote_asset(device: &Device, content: &[u8], backends: &[&str]) -> AudioAsset {
    let hash = blake3::hash(content).to_hex().to_string();
    let asset = AudioAsset::new(hash, AudioCodec::Wav, content.len() as u64);
    device.put(&asset);
    for name in backends {
        device.with(|s| {
            s.library()
                .register_location(asset.id, BackendKind::S3, name, "key")
        });
    }
    asset
}

fn files_below(path: &Path) -> usize {
    let entries = fs::read_dir(path).into_iter().flatten().flatten();
    entries
        .map(|entry| match entry.path() {
            path if path.is_dir() => files_below(&path),
            _ => 1,
        })
        .sum()
}

#[tokio::test]
async fn downloads_are_verified_before_they_are_kept() {
    let device = Device::new();
    let asset = remote_asset(&device, b"content", &[]);
    let cache = device.storage().cache();
    for bad in [&b"CONTENT"[..], b"content and more", b""] {
        let result = cache
            .write_verified(&asset.blake3, asset.byte_size, bad)
            .await;
        assert!(
            matches!(result, Err(DsotError::HashMismatch { .. })),
            "{result:?}"
        );
    }
    for hash in ["../evil", "", &asset.blake3.to_uppercase()] {
        let result = cache.write_verified(hash, 7, &b"content"[..]).await;
        assert!(matches!(result, Err(DsotError::InvalidHash(_))));
    }
    assert_eq!(files_below(&device.data_dir().join("blobs")), 0);
    assert_eq!(cache.resolve_cached_path(&asset.blake3).unwrap(), None);

    let path = cache
        .write_verified(&asset.blake3, 7, &b"content"[..])
        .await;
    let path = path.unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"content");
    assert_eq!(
        cache.resolve_cached_path(&asset.blake3).unwrap(),
        Some(path)
    );
    assert_eq!(device.local_files(CACHE_VOLUME).len(), 1);
    assert!(device.is_offered(&asset));
}

#[tokio::test]
async fn pruning_evicts_the_least_recently_used_unpinned_downloads() {
    let device = Device::new();
    audio::write_track(&device.volume("music").join("a.wav"), 1, "1", "A");
    device.scan();
    let storage = device.storage();
    let cache = storage.cache();
    let mut assets = Vec::new();
    for (index, content) in [&b"oldest"[..], b"pinned", b"middle", b"newest"]
        .iter()
        .enumerate()
    {
        let asset = remote_asset(&device, content, &[]);
        cache
            .write_verified(&asset.blake3, 6, *content)
            .await
            .unwrap();
        let path = format!("{}/{}", &asset.blake3[..2], asset.blake3);
        let accessed = i64::try_from(index).unwrap();
        device.with(|s| s.library().touch_local_file(CACHE_VOLUME, &path, accessed));
        assets.push(asset);
    }
    let [oldest, pinned, middle, newest] = &assets[..] else {
        unreachable!()
    };
    device.with(|s| s.library().pin_asset(pinned.id));

    let report = cache.prune(12).unwrap();
    assert_eq!((report.evicted, report.remaining_bytes), (2, 12));
    let cached = |asset: &AudioAsset| cache.resolve_cached_path(&asset.blake3).unwrap().is_some();
    assert!(!cached(oldest) && !cached(middle));
    assert!(cached(pinned) && cached(newest));
    assert!(!device.is_offered(oldest) && device.is_offered(newest));

    let report = cache.prune(0).unwrap();
    assert_eq!((report.evicted, report.remaining_bytes), (1, 6));
    let status = cache.status().unwrap();
    assert_eq!((status.files, status.pinned_bytes), (1, 6));
    assert_eq!(device.local_files("music").len(), 1);
    assert!(device.volume("music").join("a.wav").exists());
}

#[tokio::test]
async fn sources_are_tried_by_priority() {
    let mut device = Device::new();
    let content = audio::wav(1);
    let asset = remote_asset(&device, &content, &["lan", "cloud"]);
    let lan = Arc::new(FakeBackend::new("lan", 35).with("key", &content));
    let cloud = Arc::new(FakeBackend::new("cloud", 100).with("key", &content));
    let backends: Vec<Arc<dyn FileBackend>> = vec![cloud.clone(), lan.clone()];

    let fetcher = FileFetcher::new(device.storage(), backends.clone());
    let fetched = fetcher.fetch(&asset).await.unwrap();
    assert_eq!((fetched.source.as_str(), fetched.downloaded), ("lan", true));
    assert_eq!(fs::read(&fetched.path).unwrap(), content);
    let again = fetcher.fetch(&asset).await.unwrap();
    assert_eq!((again.source.as_str(), again.downloaded), ("_cache", false));
    assert_eq!((lan.downloads(), cloud.downloads()), (1, 0));

    fs::write(device.volume("music").join("a.wav"), &content).unwrap();
    device.scan();
    assert_eq!(fetcher.fetch(&asset).await.unwrap().source, "music");
    device.config.storage.cache_priority = 5;
    let fetcher = FileFetcher::new(device.storage(), backends);
    assert_eq!(fetcher.fetch(&asset).await.unwrap().source, "_cache");

    // A cached file that vanished falls through to the next source.
    fs::remove_dir_all(device.data_dir().join("blobs")).unwrap();
    assert_eq!(fetcher.fetch(&asset).await.unwrap().source, "music");
    fs::remove_dir_all(device.volume("music")).unwrap();
    assert_eq!(fetcher.fetch(&asset).await.unwrap().source, "lan");
}

#[tokio::test]
async fn unavailable_and_faulty_sources_are_skipped() {
    let device = Device::new();
    let content = audio::wav(1);
    let asset = remote_asset(&device, &content, &["offline", "corrupt", "good"]);
    let offline = Arc::new(FakeBackend {
        health: StorageHealth::unavailable("unplugged"),
        ..FakeBackend::new("offline", 1)
    });
    let corrupt = Arc::new(FakeBackend::new("corrupt", 2).with("key", &audio::wav(2)));
    let good = Arc::new(FakeBackend::new("good", 3).with("key", &content));

    let fetch = async |backends| {
        FileFetcher::new(device.storage(), backends)
            .fetch(&asset)
            .await
    };
    let result = fetch(vec![corrupt.clone()]).await;
    assert!(matches!(result, Err(DsotError::HashMismatch { .. })));
    let error = fetch(vec![offline.clone(), corrupt.clone()])
        .await
        .unwrap_err();
    assert!(matches!(error, DsotError::BlobNotAvailable { .. }));
    assert!(error.to_string().contains("offline: unplugged"), "{error}");
    let error = fetch(Vec::new()).await.unwrap_err();
    assert!(matches!(error, DsotError::BlobNotAvailable { .. }));

    let fetched = fetch(vec![offline.clone(), corrupt, good]).await.unwrap();
    assert_eq!(fetched.source, "good");
    assert_eq!(offline.downloads(), 0);
}

#[tokio::test]
async fn managed_volumes_store_files_by_layout() {
    let mut device = Device::new();
    device.add_volume("player", StorageMode::Managed);
    device.add_volume("archive", StorageMode::ReadOnly);
    let source = device.volume("music").join("x.wav");
    audio::write_track(&source, 1, "4", "AC/DC: Live?");
    device.scan();
    let asset = device.asset();
    let storage = device.storage();
    let backend = |name| LocalVolumeBackend::new(storage.clone(), name).unwrap();

    let player = backend("player");
    let locator = player.upload_from_path(&asset, &source).await.unwrap();
    assert_eq!(locator, "Low/Trust/1-04 - AC_DC_ Live_.wav");
    let copy = device.volume("player").join(&locator);
    assert_eq!(fs::read(&copy).unwrap(), fs::read(&source).unwrap());
    assert!(device.volume("player").join(MARKER_FILE).exists());
    assert_eq!(device.scan().added, 0);

    // Files of the user are not overwritten.
    player.delete(&locator).await.unwrap();
    assert!(!device.volume("player").join("Low").exists());
    fs::create_dir_all(copy.parent().unwrap()).unwrap();
    fs::write(&copy, "precious").unwrap();
    let locator = player.upload_from_path(&asset, &source).await.unwrap();
    assert!(locator.contains(&asset.blake3[..8]), "{locator}");
    assert_eq!(fs::read(&copy).unwrap(), b"precious");

    // Neither are files changed since the last scan deleted.
    let path = device.volume("player").join(&locator);
    fs::write(&path, "edited").unwrap();
    let error = player.delete(&locator).await.unwrap_err();
    assert!(error.to_string().contains("changed since"), "{error}");
    assert!(path.exists());

    let archive = backend("archive");
    for result in [
        archive.upload_from_path(&asset, &source).await.map(|_| ()),
        archive.delete("x.wav").await,
    ] {
        assert!(matches!(result, Err(DsotError::StorageReadOnly(_))));
    }
    // A damaged source never reaches the volume.
    fs::write(&source, "damaged").unwrap();
    fs::remove_dir_all(device.volume("player").join("Low")).unwrap();
    let result = player.upload_from_path(&asset, &source).await;
    assert!(matches!(result, Err(DsotError::HashMismatch { .. })));
    assert_eq!(files_below(&device.volume("player")), 1, "only the marker");
}

const CONFIG: &str = r#"# my devices
[storage.local.usb] # the big one
# plugged in at the desk
path = "OLD" # changes sometimes
priority   =   7

[storage.s3.b2]
bucket = "b" # paid
"#;

#[test]
fn remapping_keeps_comments_and_formatting() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    fs::write(&config, CONFIG).unwrap();
    let new = dir.path().join("new \"mount\"");
    let missing = remap_local_volume(&config, "usb", &new, None);
    assert!(matches!(missing, Err(DsotError::StorageUnavailable { .. })));
    fs::create_dir(&new).unwrap();
    remap_local_volume(&config, "usb", &new, None).unwrap();
    let quoted = format!("'{}'", new.display());
    let text = fs::read_to_string(&config).unwrap();
    assert_eq!(text, CONFIG.replace("\"OLD\"", &quoted));

    let unknown = remap_local_volume(&config, "nope", &new, None);
    assert!(matches!(unknown, Err(DsotError::BackendNotConfigured(_))));
    // The built-in volume does not have to be in the file yet.
    remap_local_volume(&config, "default", &new, None).unwrap();
    let text = fs::read_to_string(&config).unwrap();
    for line in CONFIG.replace("\"OLD\"", &quoted).lines() {
        assert!(text.contains(line), "{line}");
    }
    assert!(text.contains("[storage.local.default]\npath = "), "{text}");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
}

#[test]
fn remapping_refuses_the_wrong_drive() {
    let dir = tempfile::tempdir().unwrap();
    let drive = |name: &str, id: Option<&str>| {
        let path = dir.path().join(name);
        fs::create_dir(&path).unwrap();
        if let Some(id) = id {
            fs::write(path.join(MARKER_FILE), format!("volume_id = \"{id}\"")).unwrap();
        }
        path
    };
    let (one, two) = (
        "0190a000-0000-7000-8000-000000000001",
        "0190a000-0000-7000-8000-000000000002",
    );
    let old = drive("old", Some(one));
    let same = drive("same", Some(one));
    let other = drive("other", Some(two));
    let config = dir.path().join("config.toml");
    let text = format!("[storage.local.usb]\npath = '{}'\n", old.display());
    fs::write(&config, &text).unwrap();
    let is_mismatch = |result| matches!(result, Err(DsotError::VolumeMarkerMismatch { .. }));

    assert!(is_mismatch(remap_local_volume(
        &config, "usb", &other, None
    )));
    assert_eq!(fs::read_to_string(&config).unwrap(), text);
    // Also when the old mount is gone but the volume was seen before.
    fs::remove_dir_all(&old).unwrap();
    let known = Some(one.parse().unwrap());
    assert!(is_mismatch(remap_local_volume(
        &config, "usb", &other, known
    )));
    remap_local_volume(&config, "usb", &same, known).unwrap();
    assert!(fs::read_to_string(&config).unwrap().contains("same"));
}

#[cfg(unix)]
#[test]
fn remapping_keeps_links_and_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("dotfiles.toml");
    fs::write(&real, CONFIG).unwrap();
    fs::set_permissions(&real, fs::Permissions::from_mode(0o640)).unwrap();
    let link = dir.path().join("config.toml");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    remap_local_volume(&link, "usb", dir.path(), None).unwrap();
    assert!(link.is_symlink());
    assert!(!fs::read_to_string(&real).unwrap().contains("OLD"));
    assert_eq!(
        fs::metadata(&real).unwrap().permissions().mode() & 0o777,
        0o640
    );
}
