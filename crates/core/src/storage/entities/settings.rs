use rusqlite::Row;

use super::{LibraryEntity, opt_text, text};
use crate::model::{EntityId, LibrarySetting};
use crate::storage::projector::{ColumnKind as Kind, ColumnSpec};
use crate::sync::CellValue;

impl LibraryEntity for LibrarySetting {
    const TABLE: &'static str = "library_settings";
    const LABEL: &'static str = "setting";
    const COLUMNS: &'static [ColumnSpec] = &[
        ColumnSpec::required("setting_key", Kind::Text),
        ColumnSpec::optional("value_json", Kind::Text),
    ];
    const ORDER_BY: &'static str = "setting_key, id";

    fn id(&self) -> EntityId {
        self.id
    }

    fn deleted(&self) -> bool {
        self.deleted
    }

    fn to_values(&self) -> Vec<CellValue> {
        vec![text(&self.setting_key), opt_text(self.value_json.as_ref())]
    }

    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            setting_key: row.get("setting_key")?,
            value_json: row.get("value_json")?,
            deleted: row.get("deleted")?,
        })
    }
}
