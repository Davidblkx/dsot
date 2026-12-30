use super::*;
use crate::model::{
    Artist, AudioAsset, AudioCodec, InboxItem, InboxKind, LocalFile, LocalFileSource,
};
use crate::storage::LibraryEntity;

fn store() -> DsotStore {
    DsotStore::open_in_memory(Uuid::new_v4(), NodeId::from_public_key_bytes(&[1; 32])).unwrap()
}

fn list<E: LibraryEntity>(store: &mut DsotStore) -> Vec<E> {
    store.library().list().unwrap()
}

#[test]
fn only_empty_stores_can_join_another_library() {
    let mut store = store();
    let other = Uuid::new_v4();
    store.join_library(other).unwrap();
    assert_eq!(store.library_id(), other);
    store.library().put(&Artist::new("A")).unwrap();
    store.join_library(other).unwrap();
    let error = store.join_library(Uuid::new_v4()).unwrap_err();
    assert_eq!(error.code(), "library_not_empty");
    assert_eq!(store.library_id(), other);
}

#[test]
fn the_summary_counts_what_would_be_lost() {
    let mut store = store();
    assert_eq!(
        store.local_data_summary().unwrap(),
        LocalDataSummary::default()
    );
    let mut library = store.library();
    library.put(&Artist::new("A")).unwrap();
    let deleted = Artist::new("B");
    library.put(&deleted).unwrap();
    library.delete::<Artist>(deleted.id).unwrap();
    library.put(&InboxItem::new(InboxKind::Note, "x")).unwrap();
    for (key, name) in [([1; 32], "this one"), ([2; 32], "phone")] {
        let endpoint = HEXLOWER.encode(&key);
        library.register_device(&endpoint, name).unwrap();
    }
    let expected = LocalDataSummary {
        artists: 1,
        inbox_items: 1,
        paired_devices: 1,
        ..Default::default()
    };
    assert_eq!(store.local_data_summary().unwrap(), expected);
}

#[test]
fn a_replaced_library_leaves_nothing_but_the_index_of_files() {
    let mut store = store();
    let empty = store.root_hash().unwrap();
    let mut library = store.library();
    library.put(&Artist::new("Kraftwerk")).unwrap();
    let hash = "a".repeat(64);
    let asset = AudioAsset::new(&hash, AudioCodec::Flac, 5);
    library.put(&asset).unwrap();
    library.pin_asset(asset.id).unwrap();
    let file = LocalFile {
        volume_name: "music".into(),
        rel_path: "a.flac".into(),
        blake3: hash,
        source: LocalFileSource::Volume,
        mtime_ms: 1,
        byte_size: 5,
        last_accessed_ms: 0,
    };
    library.upsert_local_file(&file).unwrap();

    let same = store.library_id();
    store.replace_library(same).unwrap();
    assert_eq!(list::<Artist>(&mut store).len(), 1);

    let other = Uuid::new_v4();
    store.replace_library(other).unwrap();
    assert_eq!(store.library_id(), other);
    assert!(store.is_empty().unwrap());
    assert_eq!(store.root_hash().unwrap(), empty);
    assert_eq!(store.last_hlc().ts_ms, 0);
    assert!(list::<Artist>(&mut store).is_empty() && list::<AudioAsset>(&mut store).is_empty());
    let library = store.library();
    assert!(library.search("kraft").unwrap().artists.is_empty());
    assert!(library.list_pins().unwrap().is_empty());
    assert_eq!(library.local_files_in_volume("music").unwrap(), [file]);

    store.library().put(&Artist::new("Can")).unwrap();
    assert_eq!(store.library().search("can").unwrap().artists.len(), 1);
}

#[test]
fn a_replaced_library_stays_replaced_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let node = NodeId::new([1; 8]);
    let other = Uuid::new_v4();
    let mut store = DsotStore::open(dir.path(), node).unwrap();
    store.library().put(&Artist::new("A")).unwrap();
    store.replace_library(other).unwrap();
    drop(store);
    let mut store = DsotStore::open(dir.path(), node).unwrap();
    assert_eq!(store.library_id(), other);
    assert!(list::<Artist>(&mut store).is_empty());
}
