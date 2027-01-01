//! Changes made on this device.

use super::entities::LibraryEntity;
use super::library::LibraryService;
use super::{DsotStore, cells};
use crate::error::Result;
use crate::model::EntityId;
use crate::sync::{CellValue, DELETED_COLUMN, SyncCell};

/// New values for columns of a row.
type RowChange<'a> = (&'a str, EntityId, Vec<(&'a str, CellValue)>);

/// Changes of several entities that are saved together or not at all. Reads
/// do not see them before that, so each entity can only be in here once.
#[derive(Default)]
pub(super) struct Batch(Vec<RowChange<'static>>);

impl Batch {
    pub(super) fn is_empty(&self) -> bool {
        self.0.iter().all(|(_, _, changes)| changes.is_empty())
    }

    /// Like [`LibraryService::put`].
    pub(super) fn put<E: LibraryEntity>(
        &mut self,
        library: &LibraryService<'_>,
        entity: &E,
    ) -> Result<()> {
        let changes = library.changes_of(entity)?;
        self.0.push((E::TABLE, entity.id(), changes));
        Ok(())
    }

    /// Write these columns of an entity, whatever their values are now.
    pub(super) fn put_row<E: LibraryEntity>(
        &mut self,
        id: EntityId,
        changes: Vec<(&'static str, CellValue)>,
    ) {
        self.0.push((E::TABLE, id, changes));
    }

    /// Soft-delete an entity that is known to exist.
    pub(super) fn delete<E: LibraryEntity>(&mut self, id: EntityId) {
        let changes = vec![(DELETED_COLUMN, CellValue::Int(1))];
        self.0.push((E::TABLE, id, changes));
    }
}

impl LibraryService<'_> {
    pub(super) fn save(&mut self, batch: Batch) -> Result<()> {
        self.store.write_rows(batch.0)
    }
}

impl DsotStore {
    /// Write local changes to one row, all with the same new timestamp.
    pub fn write_local(
        &mut self,
        table: &str,
        row_id: EntityId,
        changes: Vec<(&str, CellValue)>,
    ) -> Result<()> {
        self.write_rows(vec![(table, row_id, changes)])
    }

    /// Write local changes to several rows in one transaction, each with its
    /// own timestamp.
    fn write_rows(&mut self, rows: Vec<RowChange<'_>>) -> Result<()> {
        let mut next_clock = self.clock.clone();
        let mut written = Vec::new();
        for (table, row_id, changes) in rows {
            if changes.is_empty() {
                continue;
            }
            let hlc = next_clock.tick()?;
            for (column, value) in changes {
                cells::check_value_size(table, column, &value)?;
                written.push(SyncCell {
                    table_name: table.to_string(),
                    row_id,
                    col_name: column.to_string(),
                    value,
                    hlc,
                });
            }
        }
        if written.is_empty() {
            return Ok(());
        }
        self.commit_with_clock(&written, next_clock)?;
        self.local_changes.notify_one();
        Ok(())
    }
}
