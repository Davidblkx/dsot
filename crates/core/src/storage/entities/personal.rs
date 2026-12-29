use rusqlite::Row;

use super::{LibraryEntity, SearchableEntity, id, text};
use crate::model::{EntityId, InboxItem, InboxKind, InboxStatus, PairedDevice};
use crate::storage::projector::{ColumnKind as Kind, ColumnSpec};
use crate::sync::CellValue;

impl SearchableEntity for InboxItem {}

impl LibraryEntity for InboxItem {
    const TABLE: &'static str = "inbox_items";
    const LABEL: &'static str = "inbox item";
    const COLUMNS: &'static [ColumnSpec] = &[
        ColumnSpec::required("kind", Kind::Text),
        ColumnSpec::required("content", Kind::Text),
        ColumnSpec::optional("status", Kind::Text),
        ColumnSpec::optional("resolved_id", Kind::Id),
    ];
    const ORDER_BY: &'static str = "id"; // UUIDv7: creation order

    fn id(&self) -> EntityId {
        self.id
    }

    fn deleted(&self) -> bool {
        self.deleted
    }

    fn to_values(&self) -> Vec<CellValue> {
        vec![
            text(self.kind.as_str()),
            text(&self.content),
            text(self.status.as_str()),
            self.resolved_id.map_or(CellValue::Null, id),
        ]
    }

    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            kind: InboxKind::from(row.get::<_, String>("kind")?),
            content: row.get("content")?,
            status: row
                .get::<_, Option<String>>("status")?
                .map_or_else(InboxStatus::default, InboxStatus::from),
            resolved_id: row.get("resolved_id")?,
            deleted: row.get("deleted")?,
        })
    }
}

impl LibraryEntity for PairedDevice {
    const TABLE: &'static str = "paired_devices";
    const LABEL: &'static str = "paired device";
    const COLUMNS: &'static [ColumnSpec] = &[
        ColumnSpec::required("endpoint_id", Kind::Text),
        ColumnSpec::required("name", Kind::Text),
    ];
    const ORDER_BY: &'static str = "name COLLATE NOCASE, id";

    fn id(&self) -> EntityId {
        self.id
    }

    fn deleted(&self) -> bool {
        self.deleted
    }

    fn to_values(&self) -> Vec<CellValue> {
        vec![text(&self.endpoint_id), text(&self.name)]
    }

    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            endpoint_id: row.get("endpoint_id")?,
            name: row.get("name")?,
            last_seen_ms: row.get("last_seen_ms")?,
            deleted: row.get("deleted")?,
        })
    }
}
