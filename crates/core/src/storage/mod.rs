//! Single-SQLite local persistence layer.
//!
//! `sync_cells` is the source of truth; the Merkle trie, domain tables and FTS5
//! indexes are derived from it. Every write updates all of them in one
//! transaction.

mod cells;
mod devices;
mod entities;
mod external_ids;
mod files;
mod library;
mod local_files;
mod lock;
mod merkle;
mod migrations;
mod projector;
mod shared;
mod sql_types;

use std::path::Path;
use std::sync::Arc;

use rusqlite::Connection;
use uuid::Uuid;

#[cfg(test)]
use cells::MAX_VALUE_BYTES;
pub(crate) use cells::cursor_after;
pub use cells::{AffectedRow, CellPage, apply_cells_in_tx};
pub use entities::{LibraryEntity, MbidEntity, SearchableEntity};
pub(crate) use files::Placement;
pub use library::{LibraryService, SearchResults};
pub use lock::DataDirLock;
pub use merkle::{Hash, is_leaf};
pub(crate) use projector::is_blake3;
pub use projector::{ColumnKind, ColumnProjector, ColumnSpec, ProjectorRegistry, TableProjector};
pub use shared::SharedStore;

use crate::error::{DsotError, Result};
use crate::model::EntityId;
use crate::sync::{
    CellValue, Hlc, HlcClock, NodeId, SCHEMA_EPOCH, SyncCell, SystemTimeSource, TimeSource,
};

const LIBRARY_ID_KEY: &str = "library_id";
const SCHEMA_EPOCH_KEY: &str = "schema_epoch";
const LAST_HLC_KEY: &str = "last_hlc";

/// The library database of one device.
pub struct DsotStore {
    conn: Connection,
    clock: HlcClock<Arc<dyn TimeSource>>,
    library_id: Uuid,
    schema_epoch: u16,
    projectors: ProjectorRegistry,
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
        let conn = Connection::open(lock.data_dir().join("dsot.db"))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        let clock = HlcClock::new(node_id, Arc::new(SystemTimeSource) as Arc<dyn TimeSource>);
        Self::initialize(conn, clock, Uuid::new_v4(), Some(lock))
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
        let clock = HlcClock::new(node_id, time);
        Self::initialize(Connection::open_in_memory()?, clock, library_id, None)
    }

    fn initialize(
        mut conn: Connection,
        mut clock: HlcClock<Arc<dyn TimeSource>>,
        new_library_id: Uuid,
        lock: Option<DataDirLock>,
    ) -> Result<Self> {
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
        tx.commit()?;

        Ok(Self {
            conn,
            clock,
            library_id,
            schema_epoch,
            projectors,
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

    /// Fail unless this device could switch to `library_id`: either it already
    /// uses it, or it holds no data yet.
    pub fn check_can_join(&self, library_id: Uuid) -> Result<()> {
        if library_id == self.library_id || self.is_empty()? {
            return Ok(());
        }
        Err(DsotError::LibraryAlreadyBound {
            local: self.library_id,
            remote: library_id,
        })
    }

    /// Switch to another library, see [`Self::check_can_join`].
    pub fn join_library(&mut self, library_id: Uuid) -> Result<()> {
        self.check_can_join(library_id)?;
        migrations::set_meta(&self.conn, LIBRARY_ID_KEY, &library_id.to_string())?;
        self.library_id = library_id;
        Ok(())
    }

    fn is_empty(&self) -> Result<bool> {
        let sql = "SELECT NOT EXISTS (SELECT 1 FROM sync_cells)";
        Ok(self.conn.query_row(sql, [], |row| row.get(0))?)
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

    /// Write local changes to one row, all with the same new timestamp.
    pub fn write_local(
        &mut self,
        table: &str,
        row_id: EntityId,
        changes: Vec<(&str, CellValue)>,
    ) -> Result<()> {
        if changes.is_empty() {
            return Ok(());
        }
        for (column, value) in &changes {
            cells::check_value_size(table, column, value)?;
        }
        let mut next_clock = self.clock.clone();
        let hlc = next_clock.tick()?;
        let cells: Vec<_> = changes
            .into_iter()
            .map(|(column, value)| SyncCell {
                table_name: table.to_string(),
                row_id,
                col_name: column.to_string(),
                value,
                hlc,
            })
            .collect();
        self.commit_with_clock(&cells, next_clock)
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
