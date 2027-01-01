//! Single-SQLite local persistence layer.
//!
//! `sync_cells` is the source of truth; the Merkle trie, domain tables and FTS5
//! indexes are derived from it. Every write updates all of them in one
//! transaction.

mod albums;
mod artists;
mod cells;
mod composers;
mod devices;
mod editions;
mod entities;
mod external_ids;
mod files;
mod join;
mod library;
mod lists;
mod local_files;
mod lock;
mod merkle;
mod migrations;
mod missing;
mod playlists;
mod projector;
mod queues;
mod settings;
mod shared;
mod sql_types;
mod writes;

use std::path::Path;
use std::sync::Arc;

use rusqlite::Connection;
use tokio::sync::{Notify, watch};
use uuid::Uuid;

pub use albums::{AlbumSummary, ArtistDiscography};
pub use artists::{
    ArtistSummary, DuplicateArtistGroup, EnrichArtistReport, EnrichArtistRequest, ExternalIdInput,
    MergeArtistsReport, MergeArtistsRequest,
};
#[cfg(test)]
use cells::MAX_VALUE_BYTES;
pub(crate) use cells::cursor_after;
pub use cells::{AffectedRow, CellPage, apply_cells_in_tx};
pub use composers::ComposerSummary;
pub use editions::{CreateVirtualEditionRequest, VirtualTrackInput};
pub use entities::{LibraryEntity, MbidEntity, SearchableEntity};
pub(crate) use files::Placement;
pub use join::LocalDataSummary;
pub use library::{LibraryService, SearchResults};
pub use lists::{ListItemDetails, PlaylistItemDetails, QueueItemDetails};
pub use lock::DataDirLock;
pub use merkle::{Hash, is_leaf};
pub(crate) use missing::MissingQuery;
pub use playlists::{PlaylistDetails, PlaylistSummary};
pub(crate) use projector::is_blake3;
pub use projector::{ColumnKind, ColumnProjector, ColumnSpec, ProjectorRegistry, TableProjector};
pub use queues::{QueueDetails, QueueOwner, QueueStep, QueueSummary, StartQueueRequest};
pub use settings::read_synced_settings;
pub use shared::SharedStore;

use crate::error::Result;
use crate::model::{LibrarySetting, SyncedSettings};
use crate::sync::{Hlc, HlcClock, NodeId, SCHEMA_EPOCH, SyncCell, SystemTimeSource, TimeSource};

const LIBRARY_ID_KEY: &str = "library_id";
const SCHEMA_EPOCH_KEY: &str = "schema_epoch";
const LAST_HLC_KEY: &str = "last_hlc";

/// The library database of one device.
pub struct DsotStore {
    conn: Connection,
    clock: HlcClock<Arc<dyn TimeSource>>,
    time: Arc<dyn TimeSource>,
    library_id: Uuid,
    schema_epoch: u16,
    projectors: ProjectorRegistry,
    local_changes: Arc<Notify>,
    settings: watch::Sender<Arc<SyncedSettings>>,
    // Declared last: released only after the connection is closed.
    _lock: Option<DataDirLock>,
}

impl DsotStore {
    /// Lock `data_dir` and open (or create) its database.
    pub fn open(data_dir: &Path, node_id: NodeId) -> Result<Self> {
        Self::open_locked(DataDirLock::acquire(data_dir)?, node_id)
    }

    /// Open the database of an already locked data directory.
    pub fn open_locked(lock: DataDirLock, node_id: NodeId) -> Result<Self> {
        settings::protect(lock.data_dir())?;
        let conn = Connection::open(lock.data_dir().join("dsot.db"))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        let time = Arc::new(SystemTimeSource);
        Self::initialize(conn, (node_id, time), Uuid::new_v4(), Some(lock))
    }

    /// Temporary database for tests.
    pub fn open_in_memory(library_id: Uuid, node_id: NodeId) -> Result<Self> {
        Self::open_in_memory_with_time(library_id, node_id, Arc::new(SystemTimeSource))
    }

    /// Like [`Self::open_in_memory`], with a controllable clock.
    pub fn open_in_memory_with_time(
        library_id: Uuid,
        node_id: NodeId,
        time: Arc<dyn TimeSource>,
    ) -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        Self::initialize(conn, (node_id, time), library_id, None)
    }

    fn initialize(
        mut conn: Connection,
        (node_id, time): (NodeId, Arc<dyn TimeSource>),
        new_library_id: Uuid,
        lock: Option<DataDirLock>,
    ) -> Result<Self> {
        let mut clock = HlcClock::new(node_id, time.clone());
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "temp_store", "MEMORY")?;
        conn.busy_timeout(std::time::Duration::from_millis(5000))?;
        conn.set_prepared_statement_cache_capacity(128);

        let projectors = ProjectorRegistry::default();
        let tx = conn.transaction()?;
        if migrations::migrate(&tx)? {
            projectors.reproject_all(&tx)?;
        }
        let library_id = match migrations::meta_parsed(&tx, LIBRARY_ID_KEY)? {
            Some(id) => id,
            None => {
                migrations::set_meta(&tx, LIBRARY_ID_KEY, &new_library_id.to_string())?;
                new_library_id
            }
        };
        let schema_epoch = match migrations::meta_parsed(&tx, SCHEMA_EPOCH_KEY)? {
            Some(epoch) => epoch,
            None => {
                migrations::set_meta(&tx, SCHEMA_EPOCH_KEY, &SCHEMA_EPOCH.to_string())?;
                SCHEMA_EPOCH
            }
        };
        if let Some(last) = migrations::meta_parsed::<Hlc>(&tx, LAST_HLC_KEY)? {
            clock.restore(last);
        }
        let settings = settings::read(&tx)?;
        tx.commit()?;

        Ok(Self {
            conn,
            clock,
            time,
            library_id,
            schema_epoch,
            projectors,
            local_changes: Arc::default(),
            settings: watch::Sender::new(Arc::new(settings)),
            _lock: lock,
        })
    }

    pub const fn library_id(&self) -> Uuid {
        self.library_id
    }

    pub const fn node_id(&self) -> NodeId {
        self.clock.node_id()
    }

    pub const fn schema_epoch(&self) -> u16 {
        self.schema_epoch
    }

    /// Most recent timestamp issued or observed.
    pub const fn last_hlc(&self) -> Hlc {
        self.clock.last()
    }

    /// Record a breaking schema change. Devices on different epochs refuse to
    /// sync with each other.
    pub fn set_schema_epoch(&mut self, epoch: u16) -> Result<()> {
        migrations::set_meta(&self.conn, SCHEMA_EPOCH_KEY, &epoch.to_string())?;
        self.schema_epoch = epoch;
        Ok(())
    }

    pub fn library(&mut self) -> LibraryService<'_> {
        LibraryService::new(self)
    }

    /// Hash identifying the full library state; equal on converged devices.
    pub fn root_hash(&self) -> Result<Hash> {
        merkle::root_hash(&self.conn)
    }

    /// Non-empty Merkle nodes directly below `prefix`.
    pub fn merkle_children(&self, prefix: &str) -> Result<Vec<(String, Hash)>> {
        merkle::children(&self.conn, prefix)
    }

    /// Recompute the Merkle trie from the stored cells.
    pub fn rebuild_merkle_from_cells(&mut self) -> Result<Hash> {
        let tx = self.conn.transaction()?;
        merkle::rebuild(&tx)?;
        tx.commit()?;
        self.root_hash()
    }

    /// Page through the cells below the given Merkle prefixes in clock order.
    pub fn cells_page(
        &self,
        prefixes: &[String],
        cursor: Option<&str>,
        limit: usize,
    ) -> Result<CellPage> {
        cells::page(&self.conn, prefixes, cursor, limit)
    }

    /// Merge cells from another device. Nothing is applied if any of them is
    /// too far in the future or exceeds the value size limit.
    pub fn apply_remote(&mut self, cells: &[SyncCell]) -> Result<()> {
        for cell in cells {
            self.clock.check_drift(&cell.hlc)?;
            cells::check_value_size(&cell.table_name, &cell.col_name, &cell.value)?;
        }
        // Observing only the newest avoids burning one counter step per cell.
        let Some(newest) = cells.iter().map(|cell| cell.hlc).max() else {
            return Ok(());
        };
        let mut next_clock = self.clock.clone();
        next_clock.receive(&newest)?;
        self.commit_with_clock(cells, next_clock)
    }

    /// Notified after every change made on this device, but not after those
    /// received from others.
    pub fn local_changes(&self) -> Arc<Notify> {
        self.local_changes.clone()
    }

    fn commit_with_clock(
        &mut self,
        cells: &[SyncCell],
        next_clock: HlcClock<Arc<dyn TimeSource>>,
    ) -> Result<()> {
        let tx = self.conn.transaction()?;
        let affected = apply_cells_in_tx(&tx, cells)?;
        self.projectors.project_affected_rows(&tx, &affected)?;
        migrations::set_meta(&tx, LAST_HLC_KEY, &next_clock.last().to_string())?;
        tx.commit()?;
        self.clock = next_clock;
        let is_setting = |row: &AffectedRow| row.table_name == LibrarySetting::TABLE;
        if affected.iter().any(is_setting) {
            self.publish_settings()?;
        }
        Ok(())
    }

    /// Install a newer schema: run `sql`, replace the given projectors and
    /// rebuild their tables from already synced cells, all atomically.
    pub fn upgrade_schema(
        &mut self,
        sql: &str,
        projectors: Vec<Arc<dyn TableProjector>>,
    ) -> Result<()> {
        let mut registry = self.projectors.clone();
        let tx = self.conn.transaction()?;
        tx.execute_batch(sql)?;
        for projector in projectors {
            let table = projector.table_name().to_string();
            registry.register(projector);
            registry.reproject_table(&tx, &table)?;
        }
        tx.commit()?;
        self.projectors = registry;
        Ok(())
    }

    /// Read one text column straight from the database, for diagnostics.
    #[doc(hidden)]
    pub fn query_text(&self, sql: &str) -> Result<Vec<String>> {
        let mut statement = self.conn.prepare(sql)?;
        let rows = statement.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

#[cfg(test)]
mod tests;
