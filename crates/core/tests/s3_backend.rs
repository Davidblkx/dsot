//! The S3 backend against a mock server on localhost.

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
use dsot_core::files::{FileBackend, FileFetcher, S3Backend, StorageHealth, build_s3_backends};
use dsot_core::model::{AudioAsset, AudioCodec, BackendKind};
use sha2::{Digest, Sha256};

fn asset(content: &[u8]) -> AudioAsset {
    let hash = blake3::hash(content).to_hex().to_string();
    AudioAsset::new(hash, AudioCodec::Wav, content.len() as u64)
}

fn reason(health: StorageHealth) -> String {
    match health {
        StorageHealth::Available => panic!("should be unavailable"),
        StorageHealth::Unavailable { reason } => reason,
    }
}

#[tokio::test]
async fn objects_are_uploaded_downloaded_and_deleted() {
    let device = Device::new();
    let server = MockS3::start().await;
    let mut config = server.config();
    config.prefix = Some("/audio".into());
    let backend = S3Backend::new("cloud", config).unwrap();
    assert_eq!(backend.health().await, StorageHealth::Available);

    let content = audio::wav(1);
    let asset = asset(&content);
    let path = device.dir.path().join("a.wav");
    fs::write(&path, &content).unwrap();
    let key = backend.upload_from_path(&asset, &path).await.unwrap();
    assert_eq!(
        key,
        format!("audio/{}/{}", &asset.blake3[..2], asset.blake3)
    );
    assert_eq!(server.object(&key).unwrap(), content);
    let requests = server.requests();
    let put = requests.iter().find(|r| r.method == "PUT").unwrap();
    let sha256 = data_encoding::HEXLOWER.encode(&Sha256::digest(&content));
    assert_eq!(put.headers["x-amz-content-sha256"], sha256);
    for request in &requests {
        let authorization = &request.headers["authorization"];
        assert!(authorization.starts_with("AWS4-HMAC-SHA256 Credential=test-key-id/"));
        assert!(!authorization.contains("test-secret"));
    }
    // Content that is already there is not sent again.
    backend.upload_from_path(&asset, &path).await.unwrap();
    assert_eq!(server.count("PUT"), 1);

    assert!(backend.exists(&key).await.unwrap());
    let cache = device.storage().cache();
    let cached = backend.download_to_cache(&asset, &key, &cache).await;
    assert_eq!(fs::read(cached.unwrap()).unwrap(), content);

    backend.delete(&key).await.unwrap();
    backend.delete(&key).await.unwrap(); // already gone
    assert!(!backend.exists(&key).await.unwrap());
    let missing = backend.download_to_cache(&asset, &key, &cache).await;
    assert!(matches!(missing, Err(DsotError::BlobNotAvailable { .. })));
}

#[tokio::test]
async fn corrupt_objects_never_reach_the_cache() {
    let device = Device::new();
    let server = MockS3::start().await;
    let backend = S3Backend::new("cloud", server.config()).unwrap();
    let asset = asset(b"original");
    let key = backend.object_key(&asset.blake3).unwrap();
    let cache = device.storage().cache();
    for corrupt in [&b"0riginal"[..], b"orig", b"original and more"] {
        server.put(&key, corrupt);
        let result = backend.download_to_cache(&asset, &key, &cache).await;
        assert!(matches!(result, Err(DsotError::HashMismatch { .. })));
    }
    assert_eq!(cache.resolve_cached_path(&asset.blake3).unwrap(), None);
    let temp = device.data_dir().join("blobs/.tmp");
    assert_eq!(fs::read_dir(temp).unwrap().count(), 0);

    // Neither do files that changed locally reach the bucket.
    let path = device.dir.path().join("a.wav");
    fs::write(&path, "0riginal").unwrap();
    server.put(&key, b"old");
    let result = backend.upload_from_path(&asset, &path).await;
    assert!(matches!(result, Err(DsotError::HashMismatch { .. })));
    assert_eq!(server.count("PUT"), 0);
}

#[tokio::test]
async fn read_only_buckets_can_only_be_read() {
    let device = Device::new();
    let server = MockS3::start().await;
    let mut config = server.config();
    config.mode = StorageMode::ReadOnly;
    let backend = S3Backend::new("cloud", config).unwrap();
    let asset = asset(b"content");
    let key = backend.object_key(&asset.blake3).unwrap();
    server.put(&key, b"content");
    let path = device.dir.path().join("a");
    fs::write(&path, "content").unwrap();
    for result in [
        backend.upload_from_path(&asset, &path).await.map(|_| ()),
        backend.delete(&key).await,
    ] {
        assert!(matches!(result, Err(DsotError::StorageReadOnly(_))));
    }
    assert!(server.requests().is_empty());
    assert!(backend.exists(&key).await.unwrap());
    let cache = device.storage().cache();
    let cached = backend.download_to_cache(&asset, &key, &cache).await;
    assert!(cached.is_ok());
}

#[tokio::test]
async fn health_explains_what_is_wrong() {
    let server = MockS3::start().await;
    let mut config = server.config();
    config.access_key_id = None;
    let backend = S3Backend::new("my-cloud", config).unwrap();
    let hint = reason(backend.health().await);
    assert!(hint.contains("DSOT_S3_MY_CLOUD_ACCESS_KEY_ID"), "{hint}");
    assert!(!hint.contains("test-secret") && !format!("{backend:?}").contains("test-secret"));
    assert!(server.requests().is_empty());

    let mut config = server.config();
    config.bucket = "other".into();
    let backend = S3Backend::new("cloud", config).unwrap();
    assert!(reason(backend.health().await).contains("does not exist"));

    let backend = S3Backend::new("cloud", server.config()).unwrap();
    server.fail_with(Some(503));
    assert!(reason(backend.health().await).contains("503"));
    // Keys restricted to objects may not look at the bucket.
    server.fail_with(Some(403));
    assert_eq!(backend.health().await, StorageHealth::Available);
    let error = backend.exists("aa/bb").await.unwrap_err().to_string();
    assert!(error.contains("403") && error.contains("cloud"), "{error}");

    let mut config = server.config();
    config.endpoint = Some("http://127.0.0.1:1".into());
    let backend = S3Backend::new("cloud", config).unwrap();
    reason(backend.health().await);
}

#[tokio::test]
async fn the_fetcher_falls_back_to_the_cloud() {
    let mut device = Device::new();
    let server = MockS3::start().await;
    device
        .config
        .storage
        .s3
        .insert("cloud".into(), server.config());
    let backend = build_s3_backends(&device.config.storage).unwrap().remove(0);
    let asset = asset(b"content");
    let key = backend.object_key(&asset.blake3).unwrap();
    server.put(&key, b"content");
    device.put(&asset);
    for (name, key) in [("offline", "key"), ("cloud", &key)] {
        device.with(|s| {
            s.library()
                .register_location(asset.id, BackendKind::S3, name, key)
        });
    }
    let offline = Arc::new(FakeBackend {
        health: StorageHealth::unavailable("asleep"),
        ..FakeBackend::new("offline", 1)
    });
    let fetcher = FileFetcher::new(device.storage(), vec![offline, backend]);
    assert_eq!(fetcher.fetch(&asset).await.unwrap().source, "cloud");
}
