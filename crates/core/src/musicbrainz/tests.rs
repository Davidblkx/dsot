use serde_json::{Value, json};
use uuid::Uuid;

use super::*;
use crate::DsotError;
use crate::model::{Artist, Recording, Release, ReleaseGroup, ReleaseGroupType, Track};
use crate::storage::{DsotStore, LibraryEntity};
use crate::sync::NodeId;

const ARTIST: &str = "83d91898-7763-47d7-b03b-b92132375c47";
const GROUP: &str = "f5093c06-23e3-404f-aeaa-40f72885ee3a";
const RELEASE: &str = "591f767a-b046-3671-afc7-aaea3804dc49";
const TRACKS: [&str; 2] = [
    "11111111-1111-4111-8111-111111111111",
    "22222222-2222-4222-8222-222222222222",
];
const RECORDINGS: [&str; 2] = [
    "33333333-3333-4333-8333-333333333333",
    "44444444-4444-4444-8444-444444444444",
];

/// Answers every lookup with the same JSON document.
struct Fixture(Value);

impl Fixture {
    fn parse<T: serde::de::DeserializeOwned>(&self) -> Result<T> {
        Ok(serde_json::from_value(self.0.clone()).unwrap())
    }
}

impl MusicBrainzProvider for Fixture {
    async fn artist(&self, _: Mbid) -> Result<mb::Artist> {
        self.parse()
    }
    async fn release_group(&self, _: Mbid) -> Result<mb::ReleaseGroup> {
        self.parse()
    }
    async fn release(&self, _: Mbid) -> Result<mb::Release> {
        self.parse()
    }
    async fn recording(&self, _: Mbid) -> Result<mb::Recording> {
        self.parse()
    }
}

fn store() -> DsotStore {
    DsotStore::open_in_memory(Uuid::new_v4(), NodeId::new([1; 8])).unwrap()
}

fn id(text: &str) -> Mbid {
    text.parse().unwrap()
}

fn only<E: LibraryEntity>(store: &mut DsotStore) -> E {
    let mut all = store.library().list().unwrap();
    assert_eq!(all.len(), 1);
    all.remove(0)
}

fn credit() -> Value {
    json!([{ "name": "Pink Floyd", "artist": {
        "id": ARTIST, "name": "Pink Floyd", "sort-name": "Pink Floyd", "disambiguation": ""
    }}])
}

fn release() -> Value {
    let track = |n: usize| {
        json!({
            "id": TRACKS[n], "title": format!("Track {n}"), "position": n + 1, "length": 1000,
            "recording": { "id": RECORDINGS[n], "title": format!("Recording {n}"),
                           "length": 2000 + n, "isrcs": ["GBN9Y1100088"] }
        })
    };
    json!({
        "id": RELEASE, "title": "The Wall", "date": "1979-11-30", "barcode": "5099902944524",
        "status": "Official", "artist-credit": credit(),
        "label-info": [{ "catalog-number": "X", "label": null },
                       { "label": { "id": "l", "name": "Harvest" } }],
        "release-group": { "id": GROUP, "title": "The Wall", "primary-type": "Album" },
        "media": [
            { "position": 1, "format": "CD", "tracks": [track(0)] },
            { "position": 2, "format": "CD", "tracks": [track(1)] }
        ]
    })
}

#[tokio::test]
async fn artist_import_is_idempotent_and_updates_in_place() {
    let mut store = store();
    let mut fixture = Fixture(json!({
        "id": ARTIST, "name": "Pink Floyd", "sort-name": "Pink Floyd", "type": "Group",
        "disambiguation": "", "aliases": [{ "name": "Floyd" }, { "name": "Floyd" }, { "name": "PF" }]
    }));
    let first = import_artist(&mut store, &fixture, id(ARTIST))
        .await
        .unwrap();
    assert_eq!(first.disambiguation, None);
    let root = store.root_hash().unwrap();
    let second = import_artist(&mut store, &fixture, id(ARTIST))
        .await
        .unwrap();
    assert_eq!(second, first);
    assert_eq!(
        store.root_hash().unwrap(),
        root,
        "nothing changed, nothing to sync"
    );
    assert_eq!(store.library().aliases_of(first.id).unwrap().len(), 2);

    fixture.0["name"] = json!("The Pink Floyd");
    fixture.0["sort-name"] = Value::Null;
    let third = import_artist(&mut store, &fixture, id(ARTIST))
        .await
        .unwrap();
    assert_eq!(third.id, first.id);
    assert_eq!(third.name, "The Pink Floyd");
    assert_eq!(third.sort_name.as_deref(), Some("Pink Floyd"), "kept");
    only::<Artist>(&mut store);
}

#[tokio::test]
async fn merged_mbids_update_the_existing_entity() {
    let mut store = store();
    let old = id("55555555-5555-4555-8555-555555555555");
    let existing = Artist {
        mbid: Some(old),
        ..Artist::new("Old")
    };
    store.library().put(&existing).unwrap();
    let fixture = Fixture(json!({ "id": ARTIST, "name": "New" }));
    let imported = import_artist(&mut store, &fixture, old).await.unwrap();
    assert_eq!(
        (imported.id, imported.mbid),
        (existing.id, Some(id(ARTIST)))
    );
}

#[tokio::test]
async fn release_group_import_links_its_artist() {
    let mut store = store();
    let mut fixture = Fixture(json!({
        "id": GROUP, "title": "The Wall", "primary-type": "Never seen before",
        "secondary-types": ["Never seen either"], "artist-credit": credit()
    }));
    let group = import_release_group(&mut store, &fixture, id(GROUP))
        .await
        .unwrap();
    assert_eq!(group.primary_type, ReleaseGroupType::Unknown);
    assert_eq!(group.artist_id, only::<Artist>(&mut store).id);

    assert_eq!(group.first_release_year, None);

    fixture.0["primary-type"] = json!("EP");
    fixture.0["first-release-date"] = json!("1979-11-30");
    let again = import_release_group(&mut store, &fixture, id(GROUP))
        .await
        .unwrap();
    assert_eq!(
        (again.id, again.primary_type),
        (group.id, ReleaseGroupType::Ep)
    );
    assert_eq!(again.first_release_year, Some(1979));
    for (second, expected) in [
        ("Live", ReleaseGroupType::Live),
        ("Compilation", ReleaseGroupType::Compilation),
        ("Soundtrack", ReleaseGroupType::Soundtrack),
        ("Remix", ReleaseGroupType::Album),
    ] {
        fixture.0["primary-type"] = json!("Album");
        fixture.0["secondary-types"] = json!([second]);
        let group = import_release_group(&mut store, &fixture, id(GROUP)).await;
        assert_eq!(group.unwrap().primary_type, expected);
    }
    only::<Artist>(&mut store);

    fixture.0["artist-credit"] = Value::Null;
    assert!(matches!(
        import_release_group(&mut store, &fixture, id(GROUP)).await,
        Err(DsotError::MusicBrainzIncomplete(_))
    ));
}

#[tokio::test]
async fn release_import_creates_the_whole_graph_once() {
    let mut store = store();
    let fixture = Fixture(release());
    let first = import_release(&mut store, &fixture, id(RELEASE))
        .await
        .unwrap();
    assert_eq!(first.format.as_deref(), Some("CD"));
    assert_eq!(first.label.as_deref(), Some("Harvest"));
    assert_eq!(first.barcode.as_deref(), Some("5099902944524"));
    let root = store.root_hash().unwrap();
    let second = import_release(&mut store, &fixture, id(RELEASE))
        .await
        .unwrap();
    assert_eq!((second, store.root_hash().unwrap()), (first.clone(), root));

    let group = only::<ReleaseGroup>(&mut store);
    assert_eq!(first.release_group_id, group.id);
    assert_eq!(group.artist_id, only::<Artist>(&mut store).id);
    let tracks = store.library().tracks_of(first.id).unwrap();
    let places: Vec<_> = tracks.iter().map(|t| (t.disc_number, t.position)).collect();
    assert_eq!(places, [(1, 1), (2, 2)]);
    let recordings = store.library().list::<Recording>().unwrap();
    assert_eq!(recordings.len(), 2);
    assert_eq!(tracks[0].recording_id, recordings[0].id);
    assert_eq!(recordings[1].duration_ms, Some(2001));
}

#[tokio::test]
async fn release_import_tolerates_missing_optional_data() {
    let mut store = store();
    let fixture = Fixture(json!({
        "id": RELEASE, "title": "Bootleg", "artist-credit": credit(),
        "release-group": { "id": GROUP, "title": "Bootleg", "primary-type": null },
        "media": [{ "format": null, "tracks": [{ "id": TRACKS[0] }] }]
    }));
    import_release(&mut store, &fixture, id(RELEASE))
        .await
        .unwrap();
    let release = only::<Release>(&mut store);
    assert_eq!(
        (release.barcode, release.format, release.label),
        (None, None, None)
    );
    assert!(store.library().list::<Track>().unwrap().is_empty());
}

#[tokio::test]
async fn recording_import_maps_all_fields() {
    let mut store = store();
    let fixture = Fixture(json!({
        "id": RECORDINGS[0], "title": "Time", "length": 413_000, "isrcs": ["GB1", "GB2"]
    }));
    let recording = import_recording(&mut store, &fixture, id(RECORDINGS[0]))
        .await
        .unwrap();
    assert_eq!(recording.duration_ms, Some(413_000));
    assert_eq!(recording.isrc.as_deref(), Some("GB1"));

    let bare = Fixture(json!({ "id": RECORDINGS[1], "title": "Untitled", "length": null }));
    let recording = import_recording(&mut store, &bare, id(RECORDINGS[1]))
        .await
        .unwrap();
    assert_eq!((recording.duration_ms, recording.isrc), (None, None));
}
