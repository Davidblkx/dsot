use uuid::Uuid;

use crate::error::DsotError;
use crate::model::{
    Artist, AudioAsset, AudioCodec, BackendKind, EntityId, FileLocation, LocalFile,
    LocalFileSource, Recording, Release, ReleaseGroup, Track,
};
use crate::storage::DsotStore;
use crate::sync::{CellValue, NodeId};

fn store() -> DsotStore {
    DsotStore::open_in_memory(Uuid::new_v4(), NodeId::new([1; 8])).unwrap()
}

fn hash(seed: &str) -> String {
    blake3::hash(seed.as_bytes()).to_hex().to_string()
}

fn local(volume: &str, rel_path: &str, source: LocalFileSource, accessed: i64) -> LocalFile {
    LocalFile {
        volume_name: volume.into(),
        rel_path: rel_path.into(),
        blake3: hash(rel_path),
        source,
        mtime_ms: 5,
        byte_size: 10,
        last_accessed_ms: accessed,
    }
}

#[test]
fn assets_and_locations_roundtrip() {
    let mut store = store();
    let mut library = store.library();
    let recording = Recording::new("Lullaby");
    let mut asset = AudioAsset {
        recording_id: Some(recording.id),
        bitrate_kbps: Some(940),
        sample_rate_hz: Some(44_100),
        channels: Some(2),
        duration_ms: Some(225_000),
        ..AudioAsset::new(hash("a"), AudioCodec::Custom("musepack".into()), 1 << 33)
    };
    library.put(&asset).unwrap();
    assert_eq!(library.assets_of(recording.id).unwrap(), [asset.clone()]);
    asset.codec = AudioCodec::Flac;
    library.put(&asset).unwrap();
    let found = library.find_asset_by_blake3(&asset.blake3).unwrap();
    assert_eq!(found, Some(asset.clone()));

    let s3 = library
        .register_location(asset.id, BackendKind::S3, "b2", "aa/key")
        .unwrap();
    library
        .register_location(asset.id, BackendKind::Peer, "me", &asset.blake3)
        .unwrap();
    assert_eq!(library.locations_of(asset.id).unwrap().len(), 2);
    assert_eq!(library.locations_by_blake3(&asset.blake3).unwrap().len(), 2);
    assert_eq!(library.locations_in(&BackendKind::S3, "b2").unwrap(), [s3]);
    library
        .remove_location(asset.id, &BackendKind::S3, "b2")
        .unwrap();
    let left = library.locations_of(asset.id).unwrap();
    assert_eq!(left[0].backend_kind, BackendKind::Peer);
    assert_eq!(left.len(), 1);

    library.delete::<AudioAsset>(asset.id).unwrap();
    assert!(library.assets_of(recording.id).unwrap().is_empty());
    assert_eq!(library.find_asset_by_blake3(&asset.blake3).unwrap(), None);
}

#[test]
fn registering_a_location_twice_changes_nothing() {
    let mut store = store();
    let asset = AudioAsset::new(hash("a"), AudioCodec::Mp3, 1);
    store.library().put(&asset).unwrap();
    let register = |store: &mut DsotStore| {
        store
            .library()
            .register_location(asset.id, BackendKind::Peer, "me", &asset.blake3)
            .unwrap()
    };
    let first = register(&mut store);
    let root = store.root_hash().unwrap();
    assert_eq!(register(&mut store), first);
    assert_eq!(store.root_hash().unwrap(), root);
    assert_eq!(store.library().list::<FileLocation>().unwrap().len(), 1);
}

#[test]
fn hashes_that_are_not_canonical_are_not_materialized() {
    let mut store = store();
    for bad in ["../evil", "ABCD", &hash("x").to_uppercase()] {
        let asset = AudioAsset::new(bad, AudioCodec::Mp3, 1);
        store.library().put(&asset).unwrap();
    }
    assert!(store.library().list::<AudioAsset>().unwrap().is_empty());
}

#[test]
fn local_state_is_never_synced() {
    let mut store = store();
    let asset = AudioAsset::new(hash("a.flac"), AudioCodec::Flac, 10);
    store.library().put(&asset).unwrap();
    let root = store.root_hash().unwrap();
    let mut library = store.library();

    let mut file = local("nas", "a.flac", LocalFileSource::Volume, 3);
    library.upsert_local_file(&file).unwrap();
    library
        .upsert_local_file(&local("_cache", "b", LocalFileSource::Cache, 2))
        .unwrap();
    library
        .upsert_local_file(&local("_cache", "c", LocalFileSource::Cache, 1))
        .unwrap();
    file.byte_size = 11;
    library.upsert_local_file(&file).unwrap();
    assert_eq!(library.local_file("nas", "a.flac").unwrap(), Some(file));
    assert_eq!(library.local_files_in_volume("nas").unwrap().len(), 1);
    assert!(library.volume_has_files("nas").unwrap());
    assert!(!library.volume_has_files("usb").unwrap());
    let paths = |library: &crate::storage::LibraryService<'_>| -> Vec<String> {
        let files = library.local_files_by_source(LocalFileSource::Cache);
        files.unwrap().into_iter().map(|f| f.rel_path).collect()
    };
    assert_eq!(paths(&library), ["c", "b"]);
    library.touch_local_file("_cache", "c", 9).unwrap();
    assert_eq!(paths(&library), ["b", "c"]);
    library.remove_local_file("nas", "a.flac").unwrap();
    assert!(
        library
            .local_files_by_blake3(&asset.blake3)
            .unwrap()
            .is_empty()
    );

    library.pin_asset(asset.id).unwrap();
    library.pin_asset(asset.id).unwrap();
    assert!(library.is_pinned(asset.id).unwrap());
    assert!(library.is_content_pinned(&asset.blake3).unwrap());
    assert_eq!(library.list_pins().unwrap().len(), 1);
    library.unpin_asset(asset.id).unwrap();
    assert!(!library.is_content_pinned(&asset.blake3).unwrap());
    assert!(matches!(
        library.pin_asset(EntityId::new()),
        Err(DsotError::NotFound { .. })
    ));
    assert_eq!(store.root_hash().unwrap(), root);
}

#[test]
fn assets_can_be_selected_through_the_catalog() {
    let mut store = store();
    let mut library = store.library();
    let artist = Artist::new("Low");
    let group = ReleaseGroup::new(artist.id, "Trust");
    let release = Release::new(group.id, "Trust");
    let recording = Recording::new("Canada");
    let track = Track::new(release.id, recording.id, 2, "Canada");
    let asset = AudioAsset {
        recording_id: Some(recording.id),
        ..AudioAsset::new(hash("a"), AudioCodec::Flac, 1)
    };
    library.put(&artist).unwrap();
    library.put(&group).unwrap();
    library.put(&release).unwrap();
    library.put(&recording).unwrap();
    library.put(&track).unwrap();
    library.put(&asset).unwrap();
    library
        .put(&AudioAsset::new(hash("b"), AudioCodec::Flac, 1))
        .unwrap();
    assert_eq!(
        library.assets_of_artist(artist.id).unwrap(),
        std::slice::from_ref(&asset)
    );
    assert_eq!(library.assets_of_release(release.id).unwrap(), [asset]);
    assert!(library.assets_of_release(EntityId::new()).is_err());
    let placement = library.placements_of(recording.id).unwrap().remove(0);
    assert_eq!(
        (&placement.track, &placement.release, &placement.group),
        (&track, &release, &group)
    );

    // Linked both ways, it is still listed once; the direct link is enough.
    let linked = Recording {
        artist_id: Some(artist.id),
        ..recording
    };
    library.put(&linked).unwrap();
    assert_eq!(library.assets_of_artist(artist.id).unwrap().len(), 1);
    library.delete::<Release>(release.id).unwrap();
    assert!(library.placements_of(linked.id).unwrap().is_empty());
    assert_eq!(library.assets_of_artist(artist.id).unwrap().len(), 1);
    let unlinked = Recording {
        artist_id: None,
        ..linked
    };
    library.put(&unlinked).unwrap();
    assert!(library.assets_of_artist(artist.id).unwrap().is_empty());
}

#[test]
fn values_out_of_range_do_not_break_reads() {
    let mut store = store();
    let asset = AudioAsset::new(hash("a"), AudioCodec::Flac, 1);
    store.library().put(&asset).unwrap();
    let huge = vec![("channels", CellValue::Int(70_000))];
    store.write_local("audio_assets", asset.id, huge).unwrap();
    assert_eq!(store.library().list::<AudioAsset>().unwrap(), [asset]);
}
