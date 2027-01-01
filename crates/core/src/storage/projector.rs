//! Materializes `sync_cells` into queryable domain tables.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use rusqlite::types::Value;
use rusqlite::{Connection, params_from_iter};
use uuid::Uuid;

use super::cells::{self, AffectedRow};
use super::entities;
use crate::error::Result;
use crate::model::{EntityId, Mbid};
use crate::sync::{CellValue, DELETED_COLUMN};

/// Writes one row of a domain table from its cells.
///
/// The result must depend only on `cells`, so every device ends up with the
/// same rows whatever order cells arrived in.
pub trait TableProjector: Send + Sync {
    fn table_name(&self) -> &str;

    fn project_row(
        &self,
        tx: &Connection,
        row_id: EntityId,
        cells: &HashMap<String, CellValue>,
    ) -> Result<()>;
}

/// Whether `text` is a BLAKE3 hash in canonical form, and so safe in paths.
pub(crate) fn is_blake3(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Type a column accepts. Cells of any other type count as missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnKind {
    Text,
    Id,
    Mbid,
    /// 64 lowercase hexadecimal digits.
    Blake3,
    U16,
    U32,
    U64,
    I64,
    Bool,
    /// Without infinity, which has no place in an order.
    Real,
}

impl ColumnKind {
    fn convert(self, value: &CellValue) -> Option<Value> {
        match (self, value) {
            (Self::Text, CellValue::Text(text)) => Some(Value::Text(text.clone())),
            (Self::Mbid, CellValue::Text(text)) => text
                .parse::<Mbid>()
                .ok()
                .map(|id| Value::Text(id.to_string())),
            (Self::Id, CellValue::Blob(bytes)) => Uuid::from_slice(bytes)
                .ok()
                .map(|_| Value::Blob(bytes.clone())),
            (Self::Blake3, CellValue::Text(text)) if is_blake3(text) => {
                Some(Value::Text(text.clone()))
            }
            (Self::U16, CellValue::Int(n)) => u16::try_from(*n).ok().map(|_| Value::Integer(*n)),
            (Self::U32, CellValue::Int(n)) => u32::try_from(*n).ok().map(|_| Value::Integer(*n)),
            (Self::U64, CellValue::Int(n)) => u64::try_from(*n).ok().map(|_| Value::Integer(*n)),
            (Self::I64, CellValue::Int(n)) => Some(Value::Integer(*n)),
            (Self::Bool, CellValue::Int(n @ 0..=1)) => Some(Value::Integer(*n)),
            (Self::Real, CellValue::Real(x)) if x.is_finite() => Some(Value::Real(*x)),
            _ => None,
        }
    }
}

/// A column copied from the cell of the same name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColumnSpec {
    pub name: &'static str,
    pub kind: ColumnKind,
    /// The row is not materialized until this column has a valid value.
    pub required: bool,
}

impl ColumnSpec {
    pub const fn required(name: &'static str, kind: ColumnKind) -> Self {
        Self {
            name,
            kind,
            required: true,
        }
    }

    pub const fn optional(name: &'static str, kind: ColumnKind) -> Self {
        Self {
            name,
            kind,
            required: false,
        }
    }
}

/// Projector for tables whose columns map one-to-one to cells. The table needs
/// a unique `id` and a `deleted` column.
#[derive(Debug, Clone)]
pub struct ColumnProjector {
    table: &'static str,
    columns: Vec<ColumnSpec>,
    upsert: String,
    delete: String,
}

impl ColumnProjector {
    pub fn new(table: &'static str, columns: &[ColumnSpec]) -> Self {
        let names: Vec<_> = columns.iter().map(|c| c.name).chain(["deleted"]).collect();
        let values: Vec<_> = (2..names.len() + 2).map(|n| format!("?{n}")).collect();
        let updates: Vec<_> = names
            .iter()
            .map(|n| format!("{n} = excluded.{n}"))
            .collect();
        Self {
            table,
            columns: columns.to_vec(),
            upsert: format!(
                "INSERT INTO {table} (id, {}) VALUES (?1, {})
                 ON CONFLICT (id) DO UPDATE SET {}",
                names.join(", "),
                values.join(", "),
                updates.join(", ")
            ),
            delete: format!("DELETE FROM {table} WHERE id = ?1"),
        }
    }
}

impl TableProjector for ColumnProjector {
    fn table_name(&self) -> &str {
        self.table
    }

    fn project_row(
        &self,
        tx: &Connection,
        row_id: EntityId,
        cells: &HashMap<String, CellValue>,
    ) -> Result<()> {
        let mut values = vec![Value::Blob(row_id.as_uuid().into_bytes().to_vec())];
        for column in &self.columns {
            let value = cells.get(column.name).and_then(|v| column.kind.convert(v));
            if value.is_none() && column.required {
                log::trace!("{} {row_id}: waiting for {}", self.table, column.name);
                tx.prepare_cached(&self.delete)?.execute([row_id])?;
                return Ok(());
            }
            values.push(value.unwrap_or(Value::Null));
        }
        let deleted = cells.get(DELETED_COLUMN) == Some(&CellValue::Int(1));
        values.push(Value::Integer(deleted.into()));
        tx.prepare_cached(&self.upsert)?
            .execute(params_from_iter(values))?;
        Ok(())
    }
}

/// Projectors by table name. Tables without one are stored and relayed, but not
/// materialized.
#[derive(Clone)]
pub struct ProjectorRegistry {
    projectors: BTreeMap<String, Arc<dyn TableProjector>>,
}

impl Default for ProjectorRegistry {
    /// Projectors for every table of this schema version.
    fn default() -> Self {
        let mut registry = Self {
            projectors: BTreeMap::new(),
        };
        for projector in entities::projectors() {
            registry.register(Arc::new(projector));
        }
        registry
    }
}

impl ProjectorRegistry {
    /// Add a projector, replacing any previous one for the same table.
    pub fn register(&mut self, projector: Arc<dyn TableProjector>) {
        self.projectors
            .insert(projector.table_name().to_string(), projector);
    }

    /// Names of all domain tables that are synced.
    pub fn tables(&self) -> impl Iterator<Item = &str> {
        self.projectors.keys().map(String::as_str)
    }

    pub fn project_affected_rows(&self, tx: &Connection, affected: &[AffectedRow]) -> Result<()> {
        for row in affected {
            if let Some(projector) = self.projectors.get(&row.table_name) {
                let cells = cells::row_cells(tx, &row.table_name, row.row_id)?;
                projector.project_row(tx, row.row_id, &cells)?;
            }
        }
        Ok(())
    }

    /// Rebuild one domain table from its cells, returning the rows visited.
    pub fn reproject_table(&self, tx: &Connection, table_name: &str) -> Result<usize> {
        let mut statement =
            tx.prepare_cached("SELECT DISTINCT row_id FROM sync_cells WHERE table_name = ?1")?;
        let rows = statement
            .query_map([table_name], |row| {
                Ok(AffectedRow {
                    table_name: table_name.to_string(),
                    row_id: row.get(0)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        self.project_affected_rows(tx, &rows)?;
        Ok(rows.len())
    }

    pub fn reproject_all(&self, tx: &Connection) -> Result<()> {
        for table in self.projectors.keys() {
            self.reproject_table(tx, table)?;
        }
        Ok(())
    }
}
