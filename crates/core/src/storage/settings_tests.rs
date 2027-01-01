use serde_json::{Value, json};
use uuid::Uuid;

use super::*;
use crate::model::Artist;
use crate::storage::DsotStore;
use crate::sync::NodeId;

fn store(number: u8) -> DsotStore {
    let node = NodeId::from_public_key_bytes(&[number; 32]);
    DsotStore::open_in_memory(Uuid::from_u128(1), node).unwrap()
}

fn put(store: &mut DsotStore, key: &str, value: Option<Value>) {
    let settings = SyncedSettings([(key.to_string(), value)].into());
    store.library().put_settings(&settings).unwrap();
}

fn settings(store: &DsotStore) -> SyncedSettings {
    let published = store.synced_settings().borrow().as_ref().clone();
    assert_eq!(published, read(&store.conn).unwrap());
    published
}

fn exchange(a: &mut DsotStore, b: &mut DsotStore) {
    let cells = |store: &DsotStore| {
        let page = store.cells_page(&[String::new()], None, 1000).unwrap();
        page.cells
    };
    let (from_a, from_b) = (cells(a), cells(b));
    a.apply_remote(&from_b).unwrap();
    b.apply_remote(&from_a).unwrap();
    assert_eq!(a.root_hash().unwrap(), b.root_hash().unwrap());
}

#[test]
fn the_last_change_wins_on_all_devices() {
    let (mut a, mut b) = (store(1), store(2));
    put(&mut a, "github.repo", Some(json!("a/a")));
    put(&mut b, "github.repo", Some(json!("b/b")));
    exchange(&mut a, &mut b);
    assert_eq!(settings(&a), settings(&b));
    assert_eq!(settings(&a).0["github.repo"], Some(json!("b/b")));
    assert_eq!(
        a.query_text("SELECT setting_key FROM library_settings")
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn unsetting_wins_over_an_older_value() {
    let (mut a, mut b) = (store(1), store(2));
    put(&mut a, "github.token", Some(json!("t")));
    put(&mut b, "github.token", None);
    exchange(&mut a, &mut b);
    assert_eq!(settings(&a).0["github.token"], None);
    assert_eq!(settings(&a), settings(&b));
}

#[test]
fn a_setting_can_be_shared_again() {
    let (mut a, mut b) = (store(1), store(2));
    put(&mut a, "playback.queue_max_saved", Some(json!(5)));
    exchange(&mut a, &mut b);
    assert!(
        a.library()
            .remove_setting("playback.queue_max_saved")
            .unwrap()
    );
    assert!(
        !a.library()
            .remove_setting("playback.queue_max_saved")
            .unwrap()
    );
    assert!(settings(&a).0.is_empty());
    // Later than the removal, which this device has not heard of.
    put(&mut b, "playback.queue_max_saved", Some(json!(6)));
    exchange(&mut a, &mut b);
    assert_eq!(settings(&a).0["playback.queue_max_saved"], Some(json!(6)));
    assert_eq!(settings(&a), settings(&b));
}

#[test]
fn the_same_value_is_not_written_twice() {
    let mut store = store(1);
    put(&mut store, "github.repo", Some(json!("a/a")));
    let hash = store.root_hash().unwrap();
    put(&mut store, "github.repo", Some(json!("a/a")));
    assert_eq!(store.root_hash().unwrap(), hash);
}

#[test]
fn rows_that_make_no_sense_are_left_out() {
    let mut store = store(1);
    let mut wrong_id = LibrarySetting::new("github.repo", Some(&json!("a/a")));
    wrong_id.id = crate::model::EntityId::new();
    let mut broken = LibrarySetting::new("github.base_url", None);
    broken.value_json = Some("{".into());
    store.library().put(&wrong_id).unwrap();
    store.library().put(&broken).unwrap();
    assert!(settings(&store).0.is_empty());
}

#[test]
fn settings_do_not_keep_a_device_from_joining() {
    let mut store = store(1);
    put(&mut store, "github.token", Some(json!("t")));
    store.join_library(Uuid::from_u128(2)).unwrap();
    assert!(settings(&store).0.contains_key("github.token"));
    store.library().put(&Artist::new("A")).unwrap();
    assert!(store.join_library(Uuid::from_u128(3)).is_err());
    store.replace_library(Uuid::from_u128(3)).unwrap();
    assert!(settings(&store).0.is_empty());
}

#[test]
fn settings_are_read_while_the_library_is_open() {
    let dir = tempfile::tempdir().unwrap();
    let read = || read_synced_settings(dir.path()).unwrap();
    assert!(read().0.is_empty());
    assert!(!dir.path().join("dsot.db").exists());
    let node = NodeId::from_public_key_bytes(&[1; 32]);
    let mut store = DsotStore::open(dir.path(), node).unwrap();
    put(&mut store, "github.repo", Some(json!("a/a")));
    assert_eq!(read(), settings(&store));
    drop(store);
    assert_eq!(read().0["github.repo"], Some(json!("a/a")));
    // A library of an older version.
    let conn = Connection::open(dir.path().join("dsot.db")).unwrap();
    conn.execute("DROP TABLE library_settings", []).unwrap();
    assert!(read().0.is_empty());
}

#[cfg(unix)]
#[test]
fn other_users_cannot_read_the_library() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let node = NodeId::from_public_key_bytes(&[1; 32]);
    let path = dir.path().join("dsot.db");
    for _ in 0..2 {
        let mut store = DsotStore::open(dir.path(), node).unwrap();
        put(&mut store, "github.token", Some(json!("t")));
        for name in ["dsot.db", "dsot.db-wal", "dsot.db-shm"] {
            let metadata = std::fs::metadata(dir.path().join(name)).unwrap();
            assert_eq!(metadata.permissions().mode() & 0o777, 0o600, "{name}");
        }
        drop(store);
        // As older versions left it.
        let open = std::fs::Permissions::from_mode(0o644);
        std::fs::set_permissions(&path, open).unwrap();
    }
}

#[test]
fn a_database_of_version_7_gets_the_shared_settings() {
    let dir = tempfile::tempdir().unwrap();
    let node = NodeId::from_public_key_bytes(&[1; 32]);
    let value = json!("me/x");
    let settings = SyncedSettings([("github.repo".to_string(), Some(value))].into());
    let mut store = DsotStore::open(dir.path(), node).unwrap();
    // The cells were relayed for newer devices, without the table.
    store.library().put_settings(&settings).unwrap();
    let sql = "DROP TABLE library_settings";
    store.conn.execute_batch(sql).unwrap();
    crate::storage::migrations::set_meta(&store.conn, "schema_migration_version", "7").unwrap();
    drop(store);
    let store = DsotStore::open(dir.path(), node).unwrap();
    assert_eq!(**store.synced_settings().borrow(), settings);
    assert_eq!(store.schema_epoch(), 1);
}
