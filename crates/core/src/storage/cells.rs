//! Reads and last-writer-wins writes of `sync_cells`.

use std::collections::{BTreeSet, HashMap};

use rusqlite::types::Type;
use rusqlite::{Connection, OptionalExtension, Row};

use super::merkle::{self, MerkleDelta};
use crate::error::Result;
use crate::model::EntityId;
use crate::sync::{CellValue, Hlc, SyncCell, SyncError};

pub(super) const MAX_VALUE_BYTES: usize = 1024 * 1024;

pub(super) fn check_value_size(table: &str, column: &str, value: &CellValue) -> Result<()> {
    let size = value.encode()?.len();
    if size > MAX_VALUE_BYTES {
        return Err(crate::error::DsotError::ValueTooLarge {
            table: table.to_string(),
            column: column.to_string(),
            size,
            limit: MAX_VALUE_BYTES,
        });
    }
    Ok(())
}

/// Upper bound for the encoded values in one page, keeping network frames
/// well below their limit.
const MAX_PAGE_BYTES: usize = 2 * 1024 * 1024;

/// A row whose cells changed and must be projected again.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct AffectedRow {
    pub table_name: String,
    pub row_id: EntityId,
}

/// Cells in clock order, plus whether more follow.
#[derive(Debug, Clone, PartialEq)]
pub struct CellPage {
    pub cells: Vec<SyncCell>,
    pub has_more: bool,
}

fn invalid_column(
    index: usize,
    kind: Type,
    error: impl std::error::Error + Send + Sync + 'static,
) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(index, kind, Box::new(error))
}

fn read_value(row: &Row<'_>, index: usize) -> rusqlite::Result<CellValue> {
    CellValue::decode(row.get_ref(index)?.as_blob()?)
        .map_err(|e| invalid_column(index, Type::Blob, e))
}

fn read_hlc(row: &Row<'_>, index: usize) -> rusqlite::Result<Hlc> {
    let text: String = row.get(index)?;
    text.parse()
        .map_err(|e: SyncError| invalid_column(index, Type::Text, e))
}

/// Expects the columns `table_name, row_id, col_name, value, hlc`.
fn read_cell(row: &Row<'_>) -> rusqlite::Result<SyncCell> {
    Ok(SyncCell {
        table_name: row.get(0)?,
        row_id: row.get(1)?,
        col_name: row.get(2)?,
        value: read_value(row, 3)?,
        hlc: read_hlc(row, 4)?,
    })
}

/// Apply cells, keeping the newest value of each. Updates `sync_cells` and the
/// Merkle trie, and returns the rows that actually changed.
pub fn apply_cells_in_tx(tx: &Connection, cells: &[SyncCell]) -> Result<Vec<AffectedRow>> {
    let mut delta = MerkleDelta::default();
    let mut affected = BTreeSet::new();
    let mut find = tx.prepare_cached(
        "SELECT value, hlc FROM sync_cells
         WHERE table_name = ?1 AND row_id = ?2 AND col_name = ?3",
    )?;
    let mut upsert = tx.prepare_cached(
        "INSERT INTO sync_cells (table_name, row_id, col_name, value, hlc)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (table_name, row_id, col_name)
         DO UPDATE SET value = excluded.value, hlc = excluded.hlc",
    )?;

    for cell in cells {
        let key = (&cell.table_name, cell.row_id, &cell.col_name);
        let stored = find
            .query_row(key, |row| Ok((read_value(row, 0)?, read_hlc(row, 1)?)))
            .optional()?;
        if let Some((value, hlc)) = stored {
            if cell.hlc <= hlc {
                continue;
            }
            let previous = SyncCell {
                value,
                hlc,
                ..cell.clone()
            };
            delta.toggle(&hlc, &previous.cell_hash()?);
        }
        upsert.execute((
            &cell.table_name,
            cell.row_id,
            &cell.col_name,
            cell.value.encode()?,
            cell.hlc.to_string(),
        ))?;
        delta.toggle(&cell.hlc, &cell.cell_hash()?);
        affected.insert(AffectedRow {
            table_name: cell.table_name.clone(),
            row_id: cell.row_id,
        });
    }
    delta.flush(tx)?;
    Ok(affected.into_iter().collect())
}

/// Current value of every cell of one row.
pub(super) fn row_cells(
    conn: &Connection,
    table: &str,
    row_id: EntityId,
) -> Result<HashMap<String, CellValue>> {
    let mut statement = conn.prepare_cached(
        "SELECT col_name, value FROM sync_cells WHERE table_name = ?1 AND row_id = ?2",
    )?;
    let rows = statement.query_map((table, row_id), |row| {
        Ok((row.get(0)?, read_value(row, 1)?))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(super) fn for_each(
    conn: &Connection,
    mut visit: impl FnMut(SyncCell) -> Result<()>,
) -> Result<()> {
    let mut statement =
        conn.prepare("SELECT table_name, row_id, col_name, value, hlc FROM sync_cells")?;
    for cell in statement.query_map([], read_cell)? {
        visit(cell?)?;
    }
    Ok(())
}

/// Position after a cell in clock order. Clocks can repeat across the columns
/// of one write, so the full key is needed.
#[derive(serde::Serialize, serde::Deserialize)]
struct Cursor(String, EntityId, String, String);

/// Cursor that resumes [`page`] right after `cell`.
pub(crate) fn cursor_after(cell: &SyncCell) -> Result<String> {
    let cursor = Cursor(
        cell.hlc.to_string(),
        cell.row_id,
        cell.table_name.clone(),
        cell.col_name.clone(),
    );
    serde_json::to_string(&cursor).map_err(|_| SyncError::InvalidCursor.into())
}

/// One page of the cells under `prefixes` (disjoint Merkle prefixes).
pub(super) fn page(
    conn: &Connection,
    prefixes: &[String],
    cursor: Option<&str>,
    limit: usize,
) -> Result<CellPage> {
    let cursor: Option<Cursor> = cursor
        .map(serde_json::from_str)
        .transpose()
        .map_err(|_| SyncError::InvalidCursor)?;
    let mut ranges = prefixes
        .iter()
        .map(|prefix| merkle::hlc_range(prefix))
        .collect::<Result<Vec<_>>>()?;
    ranges.sort();

    let mut statement = conn.prepare_cached(
        "SELECT table_name, row_id, col_name, value, hlc FROM sync_cells
         WHERE hlc >= ?1 AND hlc < ?2
           AND (?3 IS NULL OR (hlc, row_id, table_name, col_name) > (?3, ?4, ?5, ?6))
         ORDER BY hlc, row_id, table_name, col_name",
    )?;
    let mut cells = Vec::new();
    let mut bytes = 0;
    for (mut start, end) in ranges {
        let after = cursor.as_ref();
        if let Some(Cursor(hlc, ..)) = after {
            if *hlc >= end {
                continue;
            }
            start = start.max(hlc.clone());
        }
        let mut rows = statement.query((
            start,
            end,
            after.map(|c| &c.0),
            after.map(|c| c.1),
            after.map(|c| &c.2),
            after.map(|c| &c.3),
        ))?;
        while let Some(row) = rows.next()? {
            if cells.len() >= limit || bytes >= MAX_PAGE_BYTES {
                return Ok(CellPage {
                    cells,
                    has_more: true,
                });
            }
            bytes += row.get_ref(3)?.as_blob().map_or(0, <[u8]>::len);
            cells.push(read_cell(row)?);
        }
    }
    Ok(CellPage {
        cells,
        has_more: false,
    })
}
