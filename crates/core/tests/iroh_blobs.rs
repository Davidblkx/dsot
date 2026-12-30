//! File transfer between two real endpoints on this machine, without relays.

#![cfg(test)]

#[cfg(test)]
mod common;

use std::fs;
use std::sync::Arc;
use std::time::Duration;

use common::{Device, audio};
use dsot_core::DsotError;
use dsot_core::config::StorageMode;
use dsot_core::files::{FileBackend, FileFetcher, StorageHealth};
use dsot_core::model::AudioAsset;
use dsot_core::network::{DsotNode, LazyNode, NodeEvent};

async fn start(device: &Device) -> DsotNode {
    DsotNode::start(&device.identity, device.store.clone(), &device.config)
        .await
        .unwrap()
}

async fn pair(host: &DsotNode, joiner: &DsotNode) {
    let ticket = host.invite().await.unwrap();
    joiner.pair(&ticket, false).await.unwrap();
    joiner.sync_with(host.addr()).await.unwrap();
}

/// Several hundred chunk groups, and not a multiple of their size.
fn large_wav() -> Vec<u8> {
    let mut content = audio::wav(1);
    content.extend((0..5_000_001_u32).map(|n| (n.wrapping_mul(2_654_435_761) >> 24) as u8));
    content
}

#[tokio::test(flavor = "multi_thread")]
async fn files_are_served_in_place_and_verified() {
    let (a, b) = (Device::new(), Device::new());
    let content = large_wav();
    let path = a.volume("music").join("Low/large.wav");
    audio::write(&path, &content, &[]);
    a.scan();
    let (host, peer) = (start(&a).await, start(&b).await);
    pair(&host, &peer).await;

    let asset: AudioAsset = b.asset();
    let backend = peer.peer_backend(host.addr());
    assert_eq!(backend.health().await, StorageHealth::Available);
    assert!(backend.exists(&asset.blake3).await.unwrap());
    let cached = peer.fetch_blob(host.addr(), &asset).await.unwrap();
    assert!(cached.starts_with(b.data_dir()));
    assert!(fs::read(cached).unwrap() == content, "different content");
    assert!(!a.data_dir().join("blobs").exists(), "nothing was copied");
    assert!(b.is_offered(&asset));

    let unknown = AudioAsset {
        blake3: "ab".repeat(32),
        ..asset.clone()
    };
    assert!(!backend.exists(&unknown.blake3).await.unwrap());
    let result = peer.fetch_blob(host.addr(), &unknown).await;
    assert!(
        matches!(result, Err(DsotError::BlobNotAvailable { .. })),
        "{result:?}"
    );
    for result in [
        backend.upload_from_path(&asset, &path).await.map(|_| ()),
        backend.delete(&asset.blake3).await,
    ] {
        assert!(matches!(result, Err(DsotError::StorageReadOnly(_))));
    }

    // The new copy can be served in turn, now that A lost the original.
    peer.sync_with(host.addr()).await.unwrap();
    fs::remove_file(&path).unwrap();
    let fetcher = FileFetcher::new(a.storage(), vec![Arc::new(host.peer_backend(peer.addr()))]);
    let fetched = fetcher.fetch(&asset).await.unwrap();
    assert_eq!(fetched.source, b.id());
    host.shutdown().await.unwrap();
    peer.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn missing_and_changed_files_are_reported() {
    let (mut a, b) = (Device::new(), Device::new());
    a.add_volume("usb", StorageMode::ReadOnly);
    let path = a.volume("usb").join("a.wav");
    audio::write_track(&path, 1, "1", "A");
    a.scan();
    let original = fs::read(&path).unwrap();
    let (host, peer) = (start(&a).await, start(&b).await);
    pair(&host, &peer).await;
    let asset = b.asset();
    let assert_unavailable = async || {
        let result = peer.fetch_blob(host.addr(), &asset).await;
        assert!(
            matches!(result, Err(DsotError::BlobNotAvailable { .. })),
            "{result:?}"
        );
        assert!(b.local_files("_cache").is_empty());
    };

    // Same size, other content.
    let mut changed = original.clone();
    *changed.last_mut().unwrap() ^= 1;
    fs::write(&path, changed).unwrap();
    assert_unavailable().await;
    fs::write(&path, &original).unwrap();

    let away = a.dir.path().join("unplugged");
    fs::rename(a.volume("usb"), &away).unwrap();
    assert_unavailable().await;
    fs::rename(&away, a.volume("usb")).unwrap();
    peer.fetch_blob(host.addr(), &asset).await.unwrap();
    host.shutdown().await.unwrap();
    peer.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn strangers_and_removed_devices_get_nothing() {
    let (a, b) = (Device::new(), Device::new());
    audio::write_track(&a.volume("music").join("a.wav"), 1, "1", "A");
    a.scan();
    let asset = a.asset();
    let (host, peer) = (start(&a).await, start(&b).await);
    let mut events = host.subscribe();
    let assert_rejected = |result| {
        assert!(
            matches!(result, Err(DsotError::UnauthorizedPeer(_))),
            "{result:?}"
        );
    };
    assert_rejected(peer.fetch_blob(host.addr(), &asset).await);
    let event = events.recv().await.unwrap();
    assert_eq!(event, NodeEvent::PeerRejected { peer: b.id() });

    pair(&host, &peer).await;
    // Removal also applies to connections that are already open.
    let backend = peer.peer_backend(host.addr());
    assert!(backend.exists(&asset.blake3).await.unwrap());
    a.with(|s| s.library().remove_device(&b.id()));
    let cache = b.storage().cache();
    let result = backend
        .download_to_cache(&asset, &asset.blake3, &cache)
        .await;
    assert_rejected(result);
    assert!(b.local_files("_cache").is_empty());
    host.shutdown().await.unwrap();
    peer.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lazy_node_starts_only_for_peers() {
    let (a, b) = (Device::new(), Device::new());
    for (name, seed) in [("a.wav", 1), ("b.wav", 2)] {
        audio::write_track(&a.volume("music").join(name), seed, "1", name);
    }
    a.scan();
    let host = start(&a).await;
    let node = start(&b).await;
    pair(&host, &node).await;
    node.shutdown().await.unwrap();
    drop(node);

    let assets: Vec<AudioAsset> = b.list();
    fs::copy(
        a.volume("music").join("a.wav"),
        b.volume("music").join("a.wav"),
    )
    .unwrap();
    b.scan();
    let hash = &b.local_files("music")[0].blake3;
    let (local, remote): (Vec<_>, Vec<_>) = assets.iter().partition(|a| &a.blake3 == hash);
    let Device {
        identity,
        store,
        config,
        dir: _dir,
    } = b;
    let storage =
        dsot_core::files::LocalStorage::new(store.clone(), identity.endpoint_id(), &config);
    let network = Arc::new(LazyNode::new(identity, store, config));
    let fetcher = FileFetcher::new(storage, vec![network.peer(host.addr())]);
    assert_eq!(fetcher.fetch(local[0]).await.unwrap().source, "music");
    assert!(!network.is_started());
    let fetched = fetcher.fetch(remote[0]).await.unwrap();
    assert!(fetched.downloaded && network.is_started());
    let stopped = tokio::time::timeout(Duration::from_secs(20), network.shutdown());
    stopped.await.unwrap().unwrap();
    host.shutdown().await.unwrap();
}
