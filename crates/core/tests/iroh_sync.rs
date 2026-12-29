//! Real Iroh endpoints on this machine, without relays or address lookup.

#![cfg(test)]

use std::path::Path;

use dsot_core::DsotError;
use dsot_core::config::{ConfigLoadOptions, load};
use dsot_core::model::{Artist, InboxItem, InboxKind, PairedDevice, Release, ReleaseGroup};
use dsot_core::network::{DsotNode, NodeEvent, open_device};
use dsot_core::storage::{LibraryEntity, SharedStore};

struct Device {
    node: DsotNode,
    store: SharedStore,
}

impl Device {
    async fn start(dir: &Path, name: &str) -> Self {
        let (identity, store) = open_device(dir).unwrap();
        let store = SharedStore::new(store);
        let options = ConfigLoadOptions {
            data_dir: Some(dir.to_path_buf()),
            hostname: Some(name.to_string()),
            ..Default::default()
        };
        let mut config = load(&options).unwrap().config;
        config.network.relay_enabled = false;
        let node = DsotNode::start(&identity, store.clone(), &config)
            .await
            .unwrap();
        Self { node, store }
    }

    fn put<E: LibraryEntity>(&self, entity: &E) {
        self.store.with(|s| s.library().put(entity)).unwrap();
    }

    fn list<E: LibraryEntity>(&self) -> Vec<E> {
        self.store.with(|s| s.library().list()).unwrap()
    }

    fn root(&self) -> [u8; 32] {
        self.store.with(|s| s.root_hash()).unwrap()
    }
}

struct Pair {
    a: Device,
    b: Device,
    _dirs: [tempfile::TempDir; 2],
}

async fn two_devices() -> Pair {
    let dirs = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
    Pair {
        a: Device::start(dirs[0].path(), "desktop").await,
        b: Device::start(dirs[1].path(), "laptop").await,
        _dirs: dirs,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn paired_devices_converge() {
    let Pair { a, b, _dirs } = two_devices().await;
    let mut artist = Artist::new("Kraftwerk");
    a.put(&artist);
    a.put(&InboxItem::new(InboxKind::Note, "check the remasters"));

    let mut events = a.node.subscribe();
    let ticket = a.node.invite().await.unwrap().encode().unwrap();
    let host = b.node.pair(&ticket.parse().unwrap()).await.unwrap();
    assert_eq!(host.name, "desktop");
    assert_eq!(host.endpoint_id, a.node.endpoint_id().to_string());

    let stats = b.node.sync_with(a.node.addr()).await.unwrap();
    assert!(stats.cells_received > 0 && stats.cells_sent > 0);
    assert_eq!(a.root(), b.root());
    assert_eq!(b.list::<Artist>(), [artist.clone()]);

    assert!(matches!(
        events.recv().await.unwrap(),
        NodeEvent::Paired { device } if device.name == "laptop"
    ));
    assert!(matches!(
        events.recv().await.unwrap(),
        NodeEvent::SyncCompleted { .. }
    ));

    let group = ReleaseGroup::new(artist.id, "Autobahn");
    b.put(&group);
    b.put(&Release::new(group.id, "Autobahn"));
    artist.sort_name = Some("Kraftwerk".into());
    b.put(&artist);
    // This time the host initiates.
    a.node.sync_with(b.node.addr()).await.unwrap();

    assert_eq!(a.root(), b.root());
    assert_eq!(a.list::<Artist>(), [artist]);
    assert_eq!(a.list::<Release>(), b.list::<Release>());
    assert_eq!(a.list::<InboxItem>(), b.list::<InboxItem>());
    assert_eq!(a.list::<PairedDevice>(), b.list::<PairedDevice>());
    a.node.shutdown().await.unwrap();
    b.node.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn unpaired_and_removed_devices_are_rejected() {
    let Pair { a, b, _dirs } = two_devices().await;
    let attempt = b.node.sync_with(a.node.addr()).await;
    assert!(
        matches!(attempt, Err(DsotError::UnauthorizedPeer(_))),
        "{attempt:?}"
    );

    let ticket = a.node.invite().await.unwrap();
    b.node.pair(&ticket).await.unwrap();
    b.node.sync_with(a.node.addr()).await.unwrap();

    let removed = b.node.endpoint_id().to_string();
    a.store
        .with(|s| s.library().remove_device(&removed))
        .unwrap();
    let attempt = b.node.sync_with(a.node.addr()).await;
    assert!(
        matches!(attempt, Err(DsotError::UnauthorizedPeer(_))),
        "{attempt:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn tickets_work_once_and_only_with_the_right_secret() {
    let Pair { a, b, _dirs } = two_devices().await;
    let stale = a.node.invite().await.unwrap();
    let ticket = a.node.invite().await.unwrap(); // replaces the first one

    let attempt = b.node.pair(&stale).await;
    assert!(
        matches!(attempt, Err(DsotError::PairingRejected(_))),
        "{attempt:?}"
    );
    assert!(a.list::<PairedDevice>().is_empty());
    assert!(b.list::<PairedDevice>().is_empty());

    b.node.pair(&ticket).await.unwrap();
    let attempt = b.node.pair(&ticket).await;
    assert!(
        matches!(attempt, Err(DsotError::PairingRejected(_))),
        "{attempt:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn devices_with_their_own_library_cannot_join_another() {
    let Pair { a, b, _dirs } = two_devices().await;
    b.put(&Artist::new("Mine"));
    let ticket = a.node.invite().await.unwrap();
    let attempt = b.node.pair(&ticket).await;
    assert!(
        matches!(attempt, Err(DsotError::LibraryAlreadyBound { .. })),
        "{attempt:?}"
    );
    assert!(a.list::<PairedDevice>().is_empty());
}
