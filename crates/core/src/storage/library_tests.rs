use uuid::Uuid;

use super::*;
use crate::model::{InboxKind, PairedDevice, ReleaseGroupType};
use crate::storage::MAX_VALUE_BYTES;
use crate::sync::{NodeId, SyncCell};

fn store() -> DsotStore {
    DsotStore::open_in_memory(Uuid::new_v4(), NodeId::new([1; 8])).unwrap()
}

fn all_cells(store: &DsotStore) -> Vec<SyncCell> {
    store
        .cells_page(&[String::new()], None, usize::MAX)
        .unwrap()
        .cells
}

fn exercise<E>(store: &mut DsotStore, entity: E, edit: impl Fn(&mut E))
where
    E: LibraryEntity + Clone + PartialEq + std::fmt::Debug,
{
    let mut library = store.library();
    library.put(&entity).unwrap();
    assert_eq!(library.get::<E>(entity.id()).unwrap().unwrap(), entity);

    let mut edited = entity.clone();
    edit(&mut edited);
    library.put(&edited).unwrap();
    assert_eq!(library.list::<E>().unwrap(), std::slice::from_ref(&edited));

    library.delete::<E>(entity.id()).unwrap();
    assert!(library.list::<E>().unwrap().is_empty());
    assert!(library.list_including_deleted::<E>().unwrap()[0].deleted());
    assert!(library.delete::<E>(entity.id()).is_err());
    assert!(library.put(&edited).is_err(), "tombstones are permanent");
}

#[test]
fn every_entity_supports_crud() {
    let mut store = store();
    let id = EntityId::new();
    let mbid = Some("83d91898-7763-47d7-b03b-b92132375c47".parse().unwrap());
    exercise(
        &mut store,
        Artist {
            mbid,
            ..Artist::new("A")
        },
        |e| e.sort_name = Some("a".into()),
    );
    exercise(&mut store, ArtistAlias::new(id, "A"), |e| {
        e.name = "B".into()
    });
    exercise(&mut store, ReleaseGroup::new(id, "A"), |e| {
        e.primary_type = ReleaseGroupType::Custom("Mixtape".into());
    });
    exercise(&mut store, Release::new(id, "A"), |e| {
        e.barcode = Some("123".into())
    });
    exercise(&mut store, Recording::new("A"), |e| {
        e.duration_ms = Some(1_000)
    });
    exercise(&mut store, Track::new(id, id, 1, "A"), |e| {
        e.disc_number = 2
    });
    exercise(&mut store, InboxItem::new(InboxKind::Note, "A"), |e| {
        e.resolve(id)
    });
    exercise(&mut store, PairedDevice::new("endpoint", "A"), |e| {
        e.name = "B".into();
    });
}

#[test]
fn touch_device_updates_last_seen_without_changing_sync_state() {
    let mut store = store();
    let device = store.library().register_device("peer-1", "nas").unwrap();
    let root_before = store.root_hash().unwrap();

    store.library().touch_device("peer-1").unwrap();

    assert_eq!(store.root_hash().unwrap(), root_before);
    let updated = store.library().require::<PairedDevice>(device.id).unwrap();
    assert!(updated.last_seen_ms.is_some());
}

#[test]
fn put_writes_only_changed_fields() {
    let mut store = store();
    let mut artist = Artist::new("Pink Floyd");
    store.library().put(&artist).unwrap();
    let before = store.root_hash().unwrap();
    store.library().put(&artist).unwrap();
    assert_eq!(store.root_hash().unwrap(), before);

    let name_clock = all_cells(&store)[0].hlc;
    artist.sort_name = Some("Floyd, Pink".into());
    store.library().put(&artist).unwrap();
    let cells = all_cells(&store);
    assert_eq!(cells.len(), 2);
    assert_eq!(
        cells.iter().find(|c| c.col_name == "name").unwrap().hlc,
        name_clock
    );
}

#[test]
fn search_finds_prefixes_and_forgets_deleted_entities() {
    let mut store = store();
    let mut library = store.library();
    let artist = Artist::new("Sigur Rós");
    let group = ReleaseGroup::new(artist.id, "Rosary");
    let release = Release {
        label: Some("Rose Records".into()),
        ..Release::new(group.id, "X")
    };
    let recording = Recording {
        isrc: Some("ROS123".into()),
        ..Recording::new("X")
    };
    let track = Track::new(release.id, recording.id, 1, "Compass Rose");
    let item = InboxItem::new(InboxKind::Note, "listen to roses");
    library.put(&artist).unwrap();
    library.put(&group).unwrap();
    library.put(&release).unwrap();
    library.put(&recording).unwrap();
    library.put(&track).unwrap();
    library.put(&item).unwrap();

    let found = library.search("ros").unwrap();
    assert_eq!(found.artists, std::slice::from_ref(&artist));
    assert_eq!(found.release_groups, std::slice::from_ref(&group));
    assert_eq!(found.releases, std::slice::from_ref(&release));
    assert_eq!(found.recordings, std::slice::from_ref(&recording));
    assert_eq!(found.tracks, std::slice::from_ref(&track));
    assert_eq!(found.inbox_items, std::slice::from_ref(&item));
    assert_eq!(library.search("sig ro").unwrap().artists.len(), 1);

    library.delete::<Artist>(artist.id).unwrap();
    library.delete::<ReleaseGroup>(group.id).unwrap();
    library.delete::<Release>(release.id).unwrap();
    library.delete::<Recording>(recording.id).unwrap();
    library.delete::<Track>(track.id).unwrap();
    library.delete::<InboxItem>(item.id).unwrap();
    assert_eq!(library.search("ros").unwrap(), SearchResults::default());

    for odd in ["", "  ", "\"", "AND", "a OR", "* ( )", "name:x", "&&"] {
        library.search(odd).unwrap();
    }
}

#[test]
fn oversized_values_are_rejected() {
    let mut store = store();
    let item = InboxItem::new(InboxKind::Note, "x".repeat(MAX_VALUE_BYTES + 1));
    assert!(matches!(
        store.library().put(&item),
        Err(DsotError::ValueTooLarge { .. })
    ));
}
