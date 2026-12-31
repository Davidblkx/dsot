//! Merged artists on several devices.

#![cfg(test)]

use dsot_core::model::{Artist, ArtistAlias, EntityKind, ExternalId, Recording, ReleaseGroup};
use dsot_core::storage::{DsotStore, MergeArtistsRequest, SharedStore};
use dsot_core::sync::{NodeId, SyncChannel, SyncError, SyncMessage, SyncSession};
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

#[tokio::test]
async fn a_merge_reaches_the_other_devices() {
    let library_id = Uuid::new_v4();
    let peer = |node: u8| {
        SharedStore::new(DsotStore::open_in_memory(library_id, NodeId::new([node; 8])).unwrap())
    };
    let (a, b) = (peer(1), peer(2));
    let (target, source) = (Artist::new("AC/DC"), Artist::new("ACDC"));
    let group = ReleaseGroup::new(source.id, "Back in Black");
    let recording = Recording {
        artist_id: Some(source.id),
        ..Recording::new("Hells Bells")
    };
    a.with(|store| {
        let mut library = store.library();
        library.put(&target)?;
        library.put(&source)?;
        library.put(&group)?;
        library.put(&recording)?;
        library.register_external_id(EntityKind::Artist, source.id, "deezer", "115")
    })
    .unwrap();
    sync(&a, &b).await;

    // Meanwhile, somebody edits the artist that is about to go.
    b.with(|store| {
        store.library().put(&Artist {
            sort_name: Some("ACDC".into()),
            ..source.clone()
        })
    })
    .unwrap();
    a.with(|store| {
        store.library().merge_artists(&MergeArtistsRequest {
            target_id: target.id,
            source_ids: vec![source.id],
        })
    })
    .unwrap();
    sync(&a, &b).await;

    for store in [&a, &b] {
        store
            .with(|store| {
                let library = store.library();
                assert_eq!(library.list::<Artist>()?, std::slice::from_ref(&target));
                let deleted = library.list_including_deleted::<Artist>()?;
                assert!(deleted.iter().any(|x| x.id == source.id && x.deleted));
                let aliases: Vec<ArtistAlias> = library.aliases_of(target.id)?;
                assert_eq!((aliases.len(), aliases[0].name.as_str()), (1, "ACDC"));
                assert_eq!(library.release_groups_of(target.id)?[0].id, group.id);
                let moved: Recording = library.require(recording.id)?;
                assert_eq!(moved.artist_id, Some(target.id));
                let ids: Vec<ExternalId> = library.list()?;
                assert_eq!((ids.len(), ids[0].entity_id), (1, target.id));
                Ok::<_, DsotError>(())
            })
            .unwrap();
    }
}
