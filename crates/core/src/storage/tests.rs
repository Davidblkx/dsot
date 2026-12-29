use super::*;
use crate::model::Artist;

fn store() -> DsotStore {
    DsotStore::open_in_memory(Uuid::new_v4(), NodeId::new([1; 8])).unwrap()
}

fn text(value: &str) -> CellValue {
    CellValue::Text(value.into())
}

fn cell(table: &str, row_id: EntityId, column: &str, value: CellValue, ts_ms: u64) -> SyncCell {
    SyncCell {
        table_name: table.into(),
        row_id,
        col_name: column.into(),
        value,
        hlc: Hlc {
            ts_ms,
            counter: 0,
            node_id: NodeId::new([2; 8]),
        },
    }
}

fn all_cells(store: &DsotStore) -> Vec<SyncCell> {
    store
        .cells_page(&[String::new()], None, usize::MAX)
        .unwrap()
        .cells
}

#[test]
fn data_dir_is_exclusive_until_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let node = NodeId::new([1; 8]);
    let first = DsotStore::open(dir.path(), node).unwrap();
    assert!(matches!(
        DsotStore::open(dir.path(), node),
        Err(DsotError::DataDirLocked { .. })
    ));
    drop(first);
    DsotStore::open(dir.path(), node).unwrap();
}

#[test]
fn state_persists_across_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let node = NodeId::new([1; 8]);
    let mut first = DsotStore::open(dir.path(), node).unwrap();
    first.library().put(&Artist::new("Low")).unwrap();
    let expected = (
        first.library_id(),
        first.last_hlc(),
        first.root_hash().unwrap(),
    );
    drop(first);

    let mut second = DsotStore::open(dir.path(), node).unwrap();
    assert_eq!(
        (
            second.library_id(),
            second.last_hlc(),
            second.root_hash().unwrap()
        ),
        expected
    );
    assert_eq!(second.library().list::<Artist>().unwrap().len(), 1);
}

#[test]
fn databases_from_newer_versions_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let node = NodeId::new([1; 8]);
    let store = DsotStore::open(dir.path(), node).unwrap();
    migrations::set_meta(&store.conn, "schema_migration_version", "999").unwrap();
    drop(store);
    assert!(matches!(
        DsotStore::open(dir.path(), node),
        Err(DsotError::UnsupportedSchemaVersion { found: 999, .. })
    ));
}

#[test]
fn application_order_does_not_matter() {
    let (a, b) = (EntityId::new(), EntityId::new());
    let day = 86_400_000;
    let cells = vec![
        cell("artists", a, "name", text("one"), 1_000),
        cell("artists", a, "name", text("two"), 90 * day),
        cell("artists", a, "name", text("three"), 90 * day + 60_000),
        cell("artists", b, "name", text("other"), 90 * day),
        cell("artists", a, "_deleted", CellValue::Int(1), 2_000),
        cell("future", b, "x", CellValue::Real(1.5), 400 * day),
    ];
    let mut expected = None;
    for rotation in 0..cells.len() {
        for reverse in [false, true] {
            let mut order = cells.clone();
            order.rotate_left(rotation);
            if reverse {
                order.reverse();
            }
            let mut store = store();
            for cell in &order {
                store.apply_remote(std::slice::from_ref(cell)).unwrap();
            }
            let state = (all_cells(&store), store.root_hash().unwrap());
            assert_eq!(store.rebuild_merkle_from_cells().unwrap(), state.1);
            assert_eq!(*expected.get_or_insert(state.clone()), state);
        }
    }
    assert_eq!(expected.unwrap().0.len(), 4);
}

#[test]
fn older_or_equal_cells_change_nothing() {
    let id = EntityId::new();
    let mut store = store();
    store
        .apply_remote(&[cell("artists", id, "name", text("new"), 5_000)])
        .unwrap();
    let before = (all_cells(&store), store.root_hash().unwrap());
    for ts in [4_000, 5_000] {
        let stale = [cell("artists", id, "name", text("stale"), ts)];
        assert!(apply_cells_in_tx(&store.conn, &stale).unwrap().is_empty());
    }
    assert_eq!((all_cells(&store), store.root_hash().unwrap()), before);
}

#[test]
fn emptied_buckets_leave_no_nodes_behind() {
    let id = EntityId::new();
    let year = 366 * 86_400_000;
    let mut store = store();
    store
        .apply_remote(&[cell("artists", id, "name", text("a"), 1_000)])
        .unwrap();
    store
        .apply_remote(&[cell("artists", id, "name", text("b"), year)])
        .unwrap();
    let years: Vec<_> = store
        .merkle_children("")
        .unwrap()
        .into_iter()
        .map(|(p, _)| p)
        .collect();
    assert_eq!(years, ["1971"]);
    assert_eq!(store.merkle_children("1971").unwrap().len(), 1);
    assert!(store.merkle_children("1970").unwrap().is_empty());
    assert!(store.merkle_children("19").is_err());
}

#[test]
fn pages_cover_every_cell_exactly_once() {
    let mut store = store();
    for n in 0..5 {
        let mut artist = Artist::new(format!("Artist {n}"));
        artist.sort_name = Some(format!("{n}"));
        store.library().put(&artist).unwrap();
    }
    let everything = all_cells(&store);
    assert_eq!(everything.len(), 10);
    let mut paged = Vec::new();
    let mut cursor = None;
    loop {
        let page = store
            .cells_page(&[String::new()], cursor.as_deref(), 3)
            .unwrap();
        cursor = page.cells.last().map(|c| cursor_after(c).unwrap());
        paged.extend(page.cells);
        if !page.has_more {
            break;
        }
    }
    assert_eq!(paged, everything);
}

#[test]
fn unknown_tables_and_columns_are_kept_but_not_projected() {
    let id = EntityId::new();
    let mut store = store();
    store
        .apply_remote(&[
            cell("artists", id, "name", text("Pulp"), 1),
            cell("artists", id, "country", text("UK"), 2),
            cell("future_labels", id, "name", text("Harvest"), 3),
        ])
        .unwrap();
    assert_eq!(all_cells(&store).len(), 3);
    assert_eq!(store.library().require::<Artist>(id).unwrap().name, "Pulp");
}

#[test]
fn incomplete_or_mistyped_rows_wait_for_valid_cells() {
    let id = EntityId::new();
    let mut store = store();
    store
        .apply_remote(&[cell("artists", id, "sort_name", text("x"), 1)])
        .unwrap();
    store
        .apply_remote(&[cell("artists", id, "name", CellValue::Int(5), 1)])
        .unwrap();
    store
        .apply_remote(&[cell("artists", id, "mbid", text("junk"), 1)])
        .unwrap();
    assert!(store.library().list::<Artist>().unwrap().is_empty());
    store
        .apply_remote(&[cell("artists", id, "name", text("ok"), 2)])
        .unwrap();
    let artist = store.library().require::<Artist>(id).unwrap();
    assert_eq!((artist.name.as_str(), artist.mbid), ("ok", None));
}

#[test]
fn reproject_materializes_cells_stored_earlier() {
    let id = EntityId::new();
    let mut store = store();
    apply_cells_in_tx(&store.conn, &[cell("artists", id, "name", text("Can"), 1)]).unwrap();
    assert!(store.library().list::<Artist>().unwrap().is_empty());
    assert_eq!(
        store
            .projectors
            .reproject_table(&store.conn, "artists")
            .unwrap(),
        1
    );
    assert_eq!(store.library().search("can").unwrap().artists.len(), 1);
}

#[test]
fn only_empty_stores_can_join_another_library() {
    let mut store = store();
    let other = Uuid::new_v4();
    store.join_library(other).unwrap();
    assert_eq!(store.library_id(), other);
    store.library().put(&Artist::new("A")).unwrap();
    store.join_library(other).unwrap();
    assert!(matches!(
        store.join_library(Uuid::new_v4()),
        Err(DsotError::LibraryAlreadyBound { .. })
    ));
}
