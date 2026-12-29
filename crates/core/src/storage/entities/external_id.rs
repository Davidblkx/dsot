use rusqlite::Row;

use super::{LibraryEntity, id, text};
use crate::model::{EntityId, EntityKind, ExternalId};
use crate::storage::projector::{ColumnKind as Kind, ColumnSpec};
use crate::sync::CellValue;

impl LibraryEntity for ExternalId {
    const TABLE: &'static str = "external_ids";
    const LABEL: &'static str = "external id";
    const COLUMNS: &'static [ColumnSpec] = &[
        ColumnSpec::required("entity_kind", Kind::Text),
        ColumnSpec::required("entity_id", Kind::Id),
        ColumnSpec::required("provider", Kind::Text),
        ColumnSpec::required("external_id", Kind::Text),
    ];
    const ORDER_BY: &'static str = "provider, id";

    fn id(&self) -> EntityId {
        self.id
    }

    fn deleted(&self) -> bool {
        self.deleted
    }

    fn to_values(&self) -> Vec<CellValue> {
        vec![
            text(self.entity_kind.as_str()),
            id(self.entity_id),
            text(&self.provider),
            text(&self.external_id),
        ]
    }

    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            entity_kind: EntityKind::from(row.get::<_, String>("entity_kind")?),
            entity_id: row.get("entity_id")?,
            provider: row.get("provider")?,
            external_id: row.get("external_id")?,
            deleted: row.get("deleted")?,
        })
    }
}
