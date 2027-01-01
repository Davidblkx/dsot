//! Multi-peer sync over an in-memory channel.

#![cfg(test)]

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use dsot_core::model::{
    Artist, ArtistAlias, AudioAsset, AudioCodec, BackendKind, Composer, EntityId, EntityKind,
    ExternalId, FileLocation, Recording, Release, ReleaseGroup, ReleaseGroupComposer,
    ReleaseGroupContributor, ReleaseGroupType,
};
use dsot_core::storage::{
    ColumnKind, ColumnProjector, ColumnSpec, DsotStore, LibraryEntity, SharedStore, TableProjector,
};
use dsot_core::sync::{
    CellValue, NodeId, SyncCell, SyncChannel, SyncError, SyncMessage, SyncProtocolError,
    SyncSession, SyncStats, TimeSource,
};
use dsot_core::{DsotError, Result};
use rusqlite::Connection;
use tokio::sync::mpsc;
use uuid::Uuid;

const NOW: u64 = 1_800_000_000_000;

/// Advances on every read, so later writes get later timestamps.
struct TestTime(AtomicU64);

impl TimeSource for TestTime {
    fn now_ms(&self) -> u64 {
        self.0.fetch_add(1, Ordering::SeqCst)
    }
}

struct Lab {
    library_id: Uuid,
    time: Arc<TestTime>,
}

impl Lab {
    fn new() -> Self {
        Self {
            library_id: Uuid::new_v4(),
            time: Arc::new(TestTime(AtomicU64::new(NOW))),
        }
    }

    fn peer(&self, node: u8) -> SharedStore {
        self.peer_with_time(node, self.time.clone())
    }

    fn peer_with_time(&self, node: u8, time: Arc<TestTime>) -> SharedStore {
        let node = NodeId::new([node; 8]);
        SharedStore::new(DsotStore::open_in_memory_with_time(self.library_id, node, time).unwrap())
    }
}

/// Serializes every message, as a real transport would.
struct MemoryChannel {
    tx: mpsc::Sender<String>,
    rx: mpsc::Receiver<String>,
    sent: usize,
}

impl MemoryChannel {
    fn pair() -> (Self, Self) {
        let (tx_a, rx_a) = mpsc::channel(4);
        let (tx_b, rx_b) = mpsc::channel(4);
        (
            Self {
                tx: tx_a,
                rx: rx_b,
                sent: 0,
            },
            Self {
                tx: tx_b,
                rx: rx_a,
                sent: 0,
            },
        )
    }
}

impl SyncChannel for MemoryChannel {
    async fn send(&mut self, message: SyncMessage) -> Result<()> {
        self.sent += 1;
        let json = serde_json::to_string(&message).unwrap();
        self.tx
            .send(json)
            .await
            .map_err(|_| SyncError::ChannelClosed.into())
    }

    async fn recv(&mut self) -> Result<SyncMessage> {
        let json = self.rx.recv().await.ok_or(SyncError::ChannelClosed)?;
        Ok(serde_json::from_str(&json).unwrap())
    }
}

async fn try_sync(
    a: &SharedStore,
    b: &SharedStore,
    batch: u32,
) -> (Result<SyncStats>, Result<SyncStats>, usize) {
    let (mut left, mut right) = MemoryChannel::pair();
    let initiator = SyncSession::new(a.clone()).with_batch_size(batch);
    let acceptor = SyncSession::new(b.clone());
    let (sent, received) = tokio::join!(initiator.initiate(&mut left), async move {
        acceptor.accept(&mut right).await
    });
    (sent, received, left.sent)
}

async fn sync(a: &SharedStore, b: &SharedStore) -> SyncStats {
    let (initiator, acceptor, _) = try_sync(a, b, 500).await;
    let (initiator, acceptor) = (initiator.unwrap(), acceptor.unwrap());
    assert_eq!(initiator.cells_sent, acceptor.cells_received);
    assert_eq!(initiator.cells_received, acceptor.cells_sent);
    assert_eq!(root(a), root(b));
    assert_eq!(cells(a), cells(b));
    initiator
}

fn root(store: &SharedStore) -> [u8; 32] {
    store.with(|s| s.root_hash()).unwrap()
}

fn cells(store: &SharedStore) -> Vec<SyncCell> {
    store
        .with(|s| s.cells_page(&[String::new()], None, usize::MAX))
        .unwrap()
        .cells
}

fn put<E: LibraryEntity>(store: &SharedStore, entity: &E) {
    store.with(|s| s.library().put(entity)).unwrap();
}

fn artist(store: &SharedStore, id: EntityId) -> Option<Artist> {
    store.with(|s| s.library().get(id)).unwrap()
}

fn edit(store: &SharedStore, id: EntityId, change: impl FnOnce(&mut Artist)) {
    let mut value = artist(store, id).unwrap();
    change(&mut value);
    put(store, &value);
}

fn text(value: &str) -> CellValue {
    CellValue::Text(value.into())
}

#[tokio::test]
async fn identical_stores_finish_in_one_round_trip() {
    let lab = Lab::new();
    let (a, b) = (lab.peer(1), lab.peer(2));
    put(&a, &Artist::new("Neu!"));
    sync(&a, &b).await;

    let (stats, _, messages) = try_sync(&a, &b, 500).await;
    assert_eq!(stats.unwrap(), SyncStats::default());
    assert_eq!(messages, 2, "Hello and Done");
}

#[tokio::test]
async fn empty_peer_bootstraps_in_small_batches_in_both_directions() {
    let lab = Lab::new();
    let (a, b, c) = (lab.peer(1), lab.peer(2), lab.peer(3));
    for n in 0..25 {
        let mut artist = Artist::new(format!("Artist {n}"));
        artist.sort_name = Some(format!("{n:02}"));
        put(&a, &artist);
        lab.time.0.fetch_add(3_600_000 * 7, Ordering::SeqCst); // spread over many buckets
    }
    let (pushed, _, _) = try_sync(&a, &b, 3).await;
    assert_eq!(pushed.unwrap().cells_sent, 50);
    let (pulled, _, _) = try_sync(&c, &b, 3).await;
    assert_eq!(pulled.unwrap().cells_received, 50);
    let list = |s: &SharedStore| s.with(|s| s.library().list::<Artist>()).unwrap();
    assert_eq!(list(&a), list(&b));
    assert_eq!(list(&a), list(&c));
    assert_eq!(root(&a), root(&c));
}

#[tokio::test]
async fn only_the_difference_is_transferred() {
    let lab = Lab::new();
    let (a, b) = (lab.peer(1), lab.peer(2));
    for n in 0..20 {
        put(&a, &Artist::new(format!("Artist {n}")));
    }
    sync(&a, &b).await;
    lab.time.0.fetch_add(120_000, Ordering::SeqCst);
    put(&b, &Artist::new("New"));
    let stats = sync(&a, &b).await;
    assert_eq!((stats.cells_sent, stats.cells_received), (0, 1));
}

#[tokio::test]
async fn concurrent_edits_to_different_fields_merge() {
    let lab = Lab::new();
    let (a, b) = (lab.peer(1), lab.peer(2));
    let original = Artist::new("Pink Floyd");
    put(&a, &original);
    sync(&a, &b).await;

    let mbid = "83d91898-7763-47d7-b03b-b92132375c47".parse().unwrap();
    edit(&a, original.id, |x| {
        x.sort_name = Some("Floyd, Pink".into())
    });
    edit(&b, original.id, |x| x.mbid = Some(mbid));
    sync(&a, &b).await;
    for peer in [&a, &b] {
        let merged = artist(peer, original.id).unwrap();
        assert_eq!(merged.sort_name.as_deref(), Some("Floyd, Pink"));
        assert_eq!(merged.mbid, Some(mbid));
    }
}

#[tokio::test]
async fn concurrent_edits_to_the_same_field_converge_to_the_latest() {
    let lab = Lab::new();
    let (a, b) = (lab.peer(1), lab.peer(2));
    let original = Artist::new("Original");
    put(&a, &original);
    sync(&a, &b).await;
    edit(&b, original.id, |x| x.name = "From B".into());
    edit(&a, original.id, |x| x.name = "From A".into());
    sync(&b, &a).await;
    assert_eq!(artist(&a, original.id).unwrap().name, "From A");
    assert_eq!(artist(&b, original.id).unwrap().name, "From A");
}

#[tokio::test]
async fn concurrent_alias_additions_both_survive() {
    let lab = Lab::new();
    let (a, b) = (lab.peer(1), lab.peer(2));
    let owner = Artist::new("Pink Floyd");
    put(&a, &owner);
    sync(&a, &b).await;
    put(&a, &ArtistAlias::new(owner.id, "Floyd"));
    put(&b, &ArtistAlias::new(owner.id, "The Pink Floyd"));
    sync(&a, &b).await;
    for peer in [&a, &b] {
        let aliases = peer.with(|s| s.library().aliases_of(owner.id)).unwrap();
        let names: Vec<_> = aliases.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(names, ["Floyd", "The Pink Floyd"]);
    }
}

#[tokio::test]
async fn deleted_entities_never_resurrect() {
    let lab = Lab::new();
    let (a, b) = (lab.peer(1), lab.peer(2));
    let gone = Artist::new("Gone");
    put(&a, &gone);
    sync(&a, &b).await;
    a.with(|s| s.library().delete::<Artist>(gone.id)).unwrap();
    // Even a later edit made without knowing about the deletion.
    edit(&b, gone.id, |x| x.name = "Edited offline".into());
    sync(&b, &a).await;
    sync(&a, &b).await;
    assert!(artist(&a, gone.id).is_none());
    assert!(artist(&b, gone.id).is_none());
}

#[tokio::test]
async fn cells_from_the_future_are_refused() {
    let lab = Lab::new();
    let future = Arc::new(TestTime(AtomicU64::new(NOW + 3_600_000)));
    for poisoned_initiates in [true, false] {
        let good = lab.peer(1);
        let poisoned = lab.peer_with_time(2, future.clone());
        put(&good, &Artist::new("Fine"));
        put(&poisoned, &Artist::new("Poison"));
        let before = root(&good);

        let (good_result, poisoned_result) = if poisoned_initiates {
            let (p, g, _) = try_sync(&poisoned, &good, 500).await;
            (g, p)
        } else {
            let (g, p, _) = try_sync(&good, &poisoned, 500).await;
            (g, p)
        };
        assert!(matches!(
            good_result,
            Err(DsotError::Sync(SyncError::ClockDriftExceeded { .. }))
        ));
        assert!(matches!(
            poisoned_result,
            Err(DsotError::SyncProtocol(
                SyncProtocolError::ClockDriftExceeded
            ))
        ));
        assert_eq!(root(&good), before);
    }
}

fn upgrade(store: &SharedStore) {
    let artists: Vec<_> = Artist::COLUMNS
        .iter()
        .copied()
        .chain([ColumnSpec::optional("country", ColumnKind::Text)])
        .collect();
    let labels = [ColumnSpec::required("name", ColumnKind::Text)];
    store
        .with(|s| {
            s.upgrade_schema(
                "ALTER TABLE artists ADD COLUMN country TEXT;
                 CREATE TABLE labels (
                     id BLOB NOT NULL UNIQUE, name TEXT NOT NULL, deleted INTEGER NOT NULL
                 ) STRICT;",
                vec![
                    Arc::new(ColumnProjector::new("artists", &artists)),
                    Arc::new(ColumnProjector::new("labels", &labels)),
                ],
            )
        })
        .unwrap();
}

fn query(store: &SharedStore, sql: &str) -> Vec<String> {
    store.with(|s| s.query_text(sql)).unwrap()
}

#[tokio::test]
async fn older_versions_relay_and_later_materialize_newer_data() {
    let lab = Lab::new();
    let (a, b, c) = (lab.peer(1), lab.peer(2), lab.peer(3));
    upgrade(&a);
    upgrade(&c);
    let band = Artist::new("Pink Floyd");
    put(&a, &band);
    a.with(|s| {
        s.write_local("artists", band.id, vec![("country", text("UK"))])?;
        s.write_local("labels", EntityId::new(), vec![("name", text("Harvest"))])
    })
    .unwrap();

    sync(&a, &b).await;
    assert_eq!(artist(&b, band.id).unwrap(), band);
    // An edit on the old version must not disturb the unknown column.
    edit(&b, band.id, |x| x.sort_name = Some("Floyd".into()));

    sync(&c, &b).await;
    upgrade(&b);
    for peer in [&b, &c] {
        assert_eq!(query(peer, "SELECT country FROM artists"), ["UK"]);
        assert_eq!(query(peer, "SELECT sort_name FROM artists"), ["Floyd"]);
        assert_eq!(query(peer, "SELECT name FROM labels"), ["Harvest"]);
    }
}

/// Turn a store into one written by Milestone 1: no file tables or projectors.
fn downgrade_to_m1(store: &SharedStore) {
    let ignored = |table| Arc::new(Unprojected(table)) as Arc<dyn TableProjector>;
    store
        .with(|s| {
            s.upgrade_schema(
                "DROP TABLE audio_assets; DROP TABLE file_locations;",
                vec![ignored("audio_assets"), ignored("file_locations")],
            )
        })
        .unwrap();
}

/// Behaves like a missing projector: cells are kept, but not materialized.
struct Unprojected(&'static str);

impl TableProjector for Unprojected {
    fn table_name(&self) -> &str {
        self.0
    }

    fn project_row(
        &self,
        _tx: &Connection,
        _row_id: EntityId,
        _cells: &HashMap<String, CellValue>,
    ) -> Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn milestone_1_devices_relay_file_metadata() {
    let lab = Lab::new();
    let (a, old, c) = (lab.peer(1), lab.peer(2), lab.peer(3));
    downgrade_to_m1(&old);
    let asset = AudioAsset::new("ab".repeat(32), AudioCodec::Flac, 1234);
    put(&a, &asset);
    let location = a
        .with(|s| {
            s.library()
                .register_location(asset.id, BackendKind::Peer, "device-a", &asset.blake3)
        })
        .unwrap();
    put(&old, &Artist::new("From the old version"));

    sync(&a, &old).await;
    let tables = "SELECT name FROM sqlite_master WHERE name IN ('audio_assets', 'file_locations')";
    assert!(query(&old, tables).is_empty());
    sync(&c, &old).await;
    sync(&a, &old).await;
    assert_eq!(root(&a), root(&c));
    assert_eq!(root(&a), root(&old));
    let assets: Vec<AudioAsset> = c.with(|s| s.library().list()).unwrap();
    let locations: Vec<FileLocation> = c.with(|s| s.library().list()).unwrap();
    assert_eq!((assets, locations), (vec![asset], vec![location]));
}

/// Turn the recordings of a store into those of Milestone 1 and 2.
fn downgrade_recordings(store: &SharedStore) {
    let columns: Vec<_> = Recording::COLUMNS
        .iter()
        .copied()
        .filter(|column| column.name != "artist_id")
        .collect();
    store
        .with(|s| {
            s.upgrade_schema(
                "DROP INDEX idx_recordings_artist_id;
                 ALTER TABLE recordings DROP COLUMN artist_id;",
                vec![Arc::new(ColumnProjector::new("recordings", &columns))],
            )
        })
        .unwrap();
}

#[tokio::test]
async fn milestone_2_devices_relay_the_artist_of_a_recording() {
    let lab = Lab::new();
    let (a, old, c) = (lab.peer(1), lab.peer(2), lab.peer(3));
    downgrade_recordings(&old);
    let artist = Artist::new("Low");
    let recording = Recording {
        artist_id: Some(artist.id),
        ..Recording::new("Canada")
    };
    put(&a, &artist);
    put(&a, &recording);

    sync(&a, &old).await;
    assert_eq!(query(&old, "SELECT title FROM recordings"), ["Canada"]);
    sync(&c, &old).await;
    assert_eq!(root(&a), root(&old));
    assert_eq!(root(&a), root(&c));
    let recordings: Vec<Recording> = c.with(|s| s.library().list()).unwrap();
    assert_eq!(recordings, [recording]);
}

#[tokio::test]
async fn milestone_3_devices_relay_external_ids() {
    let lab = Lab::new();
    let (a, old, c) = (lab.peer(1), lab.peer(2), lab.peer(3));
    let ignored = Arc::new(Unprojected("external_ids")) as Arc<dyn TableProjector>;
    old.with(|s| s.upgrade_schema("DROP TABLE external_ids;", vec![ignored]))
        .unwrap();
    let artist = Artist::new("Low");
    put(&a, &artist);
    let id = a
        .with(|s| {
            s.library()
                .register_external_id(EntityKind::Artist, artist.id, "deezer", "1165")
        })
        .unwrap();

    sync(&a, &old).await;
    assert_eq!(query(&old, "SELECT name FROM artists"), ["Low"]);
    sync(&c, &old).await;
    assert_eq!((root(&a), root(&a)), (root(&old), root(&c)));
    let ids: Vec<ExternalId> = c.with(|s| s.library().list()).unwrap();
    assert_eq!(ids, [id]);
    let found = c.with(|s| s.library().find_by_external_id::<Artist>("deezer", "1165"));
    assert_eq!(found.unwrap(), Some(artist));
}

/// Turn a store into one of Milestone 15: albums without their new columns,
/// and no composers or contributors.
fn downgrade_albums(store: &SharedStore) {
    let old = |columns: &[ColumnSpec], new: &[&str]| -> Vec<ColumnSpec> {
        let old = columns.iter().filter(|column| !new.contains(&column.name));
        old.copied().collect()
    };
    let groups = ["first_release_year", "default_release_id"];
    let groups = old(ReleaseGroup::COLUMNS, &groups);
    let releases = old(Release::COLUMNS, &["country", "derived_from_release_id"]);
    let ignored = |table| Arc::new(Unprojected(table)) as Arc<dyn TableProjector>;
    let sql = "ALTER TABLE release_groups DROP COLUMN first_release_year;
         ALTER TABLE release_groups DROP COLUMN default_release_id;
         ALTER TABLE releases DROP COLUMN country;
         ALTER TABLE releases DROP COLUMN derived_from_release_id;
         DROP TABLE composers; DROP TABLE release_group_composers;
         DROP TABLE release_group_contributors;";
    let projectors = vec![
        Arc::new(ColumnProjector::new("release_groups", &groups)) as Arc<dyn TableProjector>,
        Arc::new(ColumnProjector::new("releases", &releases)),
        ignored("composers"),
        ignored("release_group_composers"),
        ignored("release_group_contributors"),
    ];
    store.with(|s| s.upgrade_schema(sql, projectors)).unwrap();
}

#[tokio::test]
async fn milestone_15_devices_relay_the_album_model() {
    let lab = Lab::new();
    let (a, old, c) = (lab.peer(1), lab.peer(2), lab.peer(3));
    downgrade_albums(&old);
    let (artist, guest) = (Artist::new("Miles Davis"), Artist::new("John Coltrane"));
    let mut group = ReleaseGroup {
        primary_type: ReleaseGroupType::Compilation,
        first_release_year: Some(1959),
        ..ReleaseGroup::new(artist.id, "Kind of Blue")
    };
    let source = Release::new(group.id, "50th Anniversary");
    let release = Release {
        country: Some("US".into()),
        derived_from_release_id: Some(source.id),
        ..Release::new(group.id, "Kind of Blue")
    };
    group.default_release_id = Some(release.id);
    let composer = Composer::new("Bill Evans");
    let link = ReleaseGroupComposer::new(group.id, composer.id);
    let contributor = ReleaseGroupContributor::new(group.id, guest.id);
    put(&a, &artist);
    put(&a, &guest);
    put(&a, &group);
    put(&a, &source);
    put(&a, &release);
    put(&a, &composer);
    put(&a, &link);
    put(&a, &contributor);

    sync(&a, &old).await;
    assert_eq!(
        query(&old, "SELECT title FROM release_groups"),
        ["Kind of Blue"]
    );
    // An edit on the old version keeps what it does not know.
    old.with(|s| {
        let title = vec![("title", text("Kind Of Blue"))];
        s.write_local("release_groups", group.id, title)
    })
    .unwrap();
    group.title = "Kind Of Blue".into();
    sync(&c, &old).await;
    sync(&a, &old).await;
    for store in [&a, &c] {
        store
            .with(|s| {
                let library = s.library();
                assert_eq!(
                    library.list::<ReleaseGroup>()?,
                    std::slice::from_ref(&group)
                );
                assert_eq!(library.require::<Release>(release.id)?, release);
                assert_eq!(library.list::<Composer>()?, std::slice::from_ref(&composer));
                let links = library.list::<ReleaseGroupComposer>()?;
                assert_eq!(links, std::slice::from_ref(&link));
                let contributors = library.list::<ReleaseGroupContributor>()?;
                assert_eq!(contributors, std::slice::from_ref(&contributor));
                assert_eq!(library.search("evans")?.composers.len(), 1);
                Ok::<_, DsotError>(())
            })
            .unwrap();
    }
    assert_eq!(root(&a), root(&c));
}

#[tokio::test]
async fn different_schema_epochs_refuse_to_sync() {
    let lab = Lab::new();
    let (old, new) = (lab.peer(1), lab.peer(2));
    new.with(|s| s.set_schema_epoch(2)).unwrap();
    put(&new, &Artist::new("New world"));

    let (from_old, from_new, _) = try_sync(&old, &new, 500).await;
    let (again_new, again_old, _) = try_sync(&new, &old, 500).await;
    for result in [from_old, again_old] {
        assert!(matches!(
            result,
            Err(DsotError::SyncProtocol(
                SyncProtocolError::IncompatibleSchemaEpoch {
                    local: 1,
                    remote: 2
                }
            ))
        ));
    }
    for result in [from_new, again_new] {
        assert!(matches!(
            result,
            Err(DsotError::SyncProtocol(
                SyncProtocolError::IncompatibleSchemaEpoch {
                    local: 2,
                    remote: 1
                }
            ))
        ));
    }
    assert!(cells(&old).is_empty());
}

#[tokio::test]
async fn different_libraries_refuse_to_sync() {
    let (a, b) = (Lab::new().peer(1), Lab::new().peer(2));
    let (left, right, _) = try_sync(&a, &b, 500).await;
    for result in [left, right] {
        assert!(matches!(
            result,
            Err(DsotError::SyncProtocol(
                SyncProtocolError::LibraryMismatch { .. }
            ))
        ));
    }
}
