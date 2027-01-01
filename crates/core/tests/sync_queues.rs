//! Playlists and queues on several devices.

#![cfg(test)]

use std::sync::Arc;

use dsot_core::config::PlaybackConfig;
use dsot_core::model::{EntityId, Playlist, PlaylistItem, Queue, QueueItem, Recording};
use dsot_core::storage::{
    ColumnProjector, DsotStore, LibraryEntity, QueueDetails, QueueOwner, QueueStep, SharedStore,
    StartQueueRequest, TableProjector,
};
use dsot_core::sync::{NodeId, SCHEMA_EPOCH, SyncChannel, SyncError, SyncMessage, SyncSession};
use dsot_core::{DsotError, Result};
use tokio::sync::mpsc;
use uuid::Uuid;

struct Channel(mpsc::Sender<SyncMessage>, mpsc::Receiver<SyncMessage>);

impl SyncChannel for Channel {
    async fn send(&mut self, message: SyncMessage) -> Result<()> {
        let sent = self.0.send(message).await;
        sent.map_err(|_| SyncError::ChannelClosed.into())
    }

    async fn recv(&mut self) -> Result<SyncMessage> {
        let received = self.1.recv().await;
        received.ok_or_else(|| SyncError::ChannelClosed.into())
    }
}

async fn sync(a: &SharedStore, b: &SharedStore) {
    let ((tx_a, rx_a), (tx_b, rx_b)) = (mpsc::channel(4), mpsc::channel(4));
    let (mut left, mut right) = (Channel(tx_a, rx_b), Channel(tx_b, rx_a));
    let (initiator, acceptor) = (SyncSession::new(a.clone()), SyncSession::new(b.clone()));
    let (sent, received) = tokio::join!(initiator.initiate(&mut left), acceptor.accept(&mut right));
    sent.unwrap();
    received.unwrap();
    let root = |store: &SharedStore| store.with(|store| store.root_hash()).unwrap();
    assert_eq!(root(a), root(b));
}

fn peers<const N: usize>() -> [SharedStore; N] {
    let library_id = Uuid::new_v4();
    let mut node = 0;
    [(); N].map(|()| {
        node += 1;
        SharedStore::new(DsotStore::open_in_memory(library_id, NodeId::new([node; 8])).unwrap())
    })
}

fn recordings(store: &SharedStore, titles: &[&str]) -> Vec<EntityId> {
    let save = |title: &&str| {
        let recording = Recording::new(*title);
        store.with(|s| s.library().put(&recording)).unwrap();
        recording.id
    };
    titles.iter().map(save).collect()
}

fn start(store: &SharedStore, recordings: &[EntityId]) -> QueueDetails {
    let request = StartQueueRequest {
        recordings: recordings.to_vec(),
        ..Default::default()
    };
    let owner = QueueOwner {
        device_id: "pi".into(),
        device_name: "Raspberry Pi".into(),
    };
    let limits = PlaybackConfig::default();
    store
        .with(|s| s.library().start_queue(request, owner, limits))
        .unwrap()
}

fn titles(store: &SharedStore, queue: EntityId) -> Vec<String> {
    let details = store.with(|s| s.library().queue_details(queue)).unwrap();
    details.items.into_iter().map(|item| item.title).collect()
}

#[tokio::test]
async fn two_devices_edit_the_same_queue() {
    let [a, b] = peers();
    let ids = recordings(&a, &["A", "B", "C", "D", "E", "F"]);
    let queue = start(&a, &ids[..4]);
    let id = queue.queue.id;
    sync(&a, &b).await;
    let on_b = b.with(|s| s.library().queue_details(id)).unwrap();
    assert!(on_b.queue.live && !on_b.is_active_here);
    assert_eq!((&on_b.queue, &on_b.items), (&queue.queue, &queue.items));
    assert!(b.with(|s| s.library().active_queue()).unwrap().is_none());

    // At the same time: both add something, and the order is changed.
    let moved = queue.items[3].id;
    a.with(|s| s.library().reorder_queue_item(id, moved, 1))
        .unwrap();
    a.with(|s| s.library().add_to_queue(id, &ids[4..5], false))
        .unwrap();
    b.with(|s| {
        s.library().resume_queue(id)?;
        s.library().add_to_queue(id, &ids[5..], false)
    })
    .unwrap();
    sync(&b, &a).await;
    let mut merged = titles(&a, id);
    assert_eq!(titles(&b, id), merged);
    assert_eq!(merged[..4], ["A", "D", "B", "C"]);
    merged.sort();
    assert_eq!(merged, ["A", "B", "C", "D", "E", "F"]);
    for store in [&a, &b] {
        let active = store.with(|s| s.library().active_queue()).unwrap();
        assert_eq!(active.unwrap().queue.id, id, "shared by both");
    }

    // Each of them has its own random order, and one of them wins.
    a.with(|s| s.library().shuffle_queue(id)).unwrap();
    b.with(|s| s.library().shuffle_queue(id)).unwrap();
    sync(&a, &b).await;
    let order = titles(&a, id);
    assert_eq!((order.len(), order[0].as_str()), (6, "A"));
    assert_eq!(titles(&b, id), order);

    // What one skips to is where the other goes on.
    let last = a.with(|s| s.library().queue_details(id)).unwrap().items[5].id;
    b.with(|s| s.library().set_active_queue_item(id, last))
        .unwrap();
    sync(&b, &a).await;
    a.with(|s| {
        let active = s.library().active_queue()?.unwrap();
        assert_eq!(active.queue.active_item_id, Some(last));
        assert_eq!(s.library().next_queue_item(id, QueueStep::default())?, None);
        Ok::<_, DsotError>(())
    })
    .unwrap();
}

/// Like a device of Milestone 16.
fn without_queues(store: &SharedStore) {
    struct Unprojected(&'static str);
    impl TableProjector for Unprojected {
        fn table_name(&self) -> &str {
            self.0
        }

        fn project_row(
            &self,
            _: &rusqlite::Connection,
            _: EntityId,
            _: &std::collections::HashMap<String, dsot_core::sync::CellValue>,
        ) -> Result<()> {
            Ok(())
        }
    }
    let tables = ["playlists", "playlist_items", "queues", "queue_items"];
    let ignored = tables.map(|table| Arc::new(Unprojected(table)) as Arc<dyn TableProjector>);
    let sql = "DROP TABLE playlists; DROP TABLE playlist_items; DROP TABLE queues;
               DROP TABLE queue_items;";
    store
        .with(|s| s.upgrade_schema(sql, ignored.to_vec()))
        .unwrap();
}

fn all<E: LibraryEntity>(store: &SharedStore) -> Vec<E> {
    store.with(|s| s.library().list()).unwrap()
}

#[tokio::test]
async fn milestone_16_devices_relay_playlists_and_queues() {
    let [a, old, c] = peers();
    without_queues(&old);
    let ids = recordings(&a, &["A", "B"]);
    let playlist = Playlist {
        description: Some("two songs".into()),
        ..Playlist::new("Mix", 5)
    };
    a.with(|s| s.library().create_playlist(&playlist, &ids))
        .unwrap();
    let queue = start(&a, &ids);
    sync(&a, &old).await;
    sync(&c, &old).await;
    assert_eq!(all::<Playlist>(&c), [playlist]);
    assert_eq!(all::<PlaylistItem>(&c), all::<PlaylistItem>(&a));
    assert_eq!(all::<Queue>(&c), [queue.queue]);
    assert_eq!(all::<QueueItem>(&c), all::<QueueItem>(&a));
    assert_eq!(c.with(|s| Ok(s.schema_epoch())).unwrap(), SCHEMA_EPOCH);
    assert_eq!(SCHEMA_EPOCH, 1);

    // The tables can be built again from what was synced.
    let (items, found) = (all::<QueueItem>(&c), all::<Playlist>(&c));
    let projectors = vec![
        Arc::new(ColumnProjector::new("queue_items", QueueItem::COLUMNS))
            as Arc<dyn TableProjector>,
        Arc::new(ColumnProjector::new("playlists", Playlist::COLUMNS)),
    ];
    let sql = "DELETE FROM queue_items; DELETE FROM playlists;";
    c.with(|s| s.upgrade_schema(sql, projectors)).unwrap();
    assert_eq!((all::<QueueItem>(&c), all::<Playlist>(&c)), (items, found));
    assert_eq!(
        c.with(|s| s.library().search("songs"))
            .unwrap()
            .playlists
            .len(),
        1
    );
}
