//! Playlists, queues and what is in them.

use rusqlite::Row;

use super::{LibraryEntity, SearchableEntity, id, opt_text, text};
use crate::model::{EntityId, LoopMode, Playlist, PlaylistItem, Queue, QueueItem};
use crate::storage::projector::{ColumnKind as Kind, ColumnSpec};
use crate::sync::CellValue;

impl SearchableEntity for Playlist {}

impl LibraryEntity for Playlist {
    const TABLE: &'static str = "playlists";
    const LABEL: &'static str = "playlist";
    const COLUMNS: &'static [ColumnSpec] = &[
        ColumnSpec::required("name", Kind::Text),
        ColumnSpec::optional("description", Kind::Text),
        ColumnSpec::required("created_at_ms", Kind::I64),
        ColumnSpec::required("updated_at_ms", Kind::I64),
    ];
    const ORDER_BY: &'static str = "name COLLATE NOCASE, id";

    fn id(&self) -> EntityId {
        self.id
    }

    fn deleted(&self) -> bool {
        self.deleted
    }

    fn to_values(&self) -> Vec<CellValue> {
        vec![
            text(&self.name),
            opt_text(self.description.as_ref()),
            CellValue::Int(self.created_at_ms),
            CellValue::Int(self.updated_at_ms),
        ]
    }

    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            name: row.get("name")?,
            description: row.get("description")?,
            created_at_ms: row.get("created_at_ms")?,
            updated_at_ms: row.get("updated_at_ms")?,
            deleted: row.get("deleted")?,
        })
    }
}

impl LibraryEntity for PlaylistItem {
    const TABLE: &'static str = "playlist_items";
    const LABEL: &'static str = "playlist item";
    const COLUMNS: &'static [ColumnSpec] = &[
        ColumnSpec::required("playlist_id", Kind::Id),
        ColumnSpec::required("recording_id", Kind::Id),
        ColumnSpec::required("position", Kind::Real),
        ColumnSpec::required("added_at_ms", Kind::I64),
    ];
    const ORDER_BY: &'static str = "position, id";

    fn id(&self) -> EntityId {
        self.id
    }

    fn deleted(&self) -> bool {
        self.deleted
    }

    fn to_values(&self) -> Vec<CellValue> {
        vec![
            id(self.playlist_id),
            id(self.recording_id),
            CellValue::Real(self.position),
            CellValue::Int(self.added_at_ms),
        ]
    }

    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            playlist_id: row.get("playlist_id")?,
            recording_id: row.get("recording_id")?,
            position: row.get("position")?,
            added_at_ms: row.get("added_at_ms")?,
            deleted: row.get("deleted")?,
        })
    }
}

impl LibraryEntity for Queue {
    const TABLE: &'static str = "queues";
    const LABEL: &'static str = "queue";
    const COLUMNS: &'static [ColumnSpec] = &[
        ColumnSpec::optional("name", Kind::Text),
        ColumnSpec::required("device_id", Kind::Text),
        ColumnSpec::required("device_name", Kind::Text),
        ColumnSpec::required("created_at_ms", Kind::I64),
        ColumnSpec::required("updated_at_ms", Kind::I64),
        ColumnSpec::required("live", Kind::Bool),
        ColumnSpec::optional("active_item_id", Kind::Id),
        ColumnSpec::required("loop_mode", Kind::Text),
        ColumnSpec::optional("source_playlist_id", Kind::Id),
    ];
    const ORDER_BY: &'static str = "updated_at_ms DESC, id DESC";

    fn id(&self) -> EntityId {
        self.id
    }

    fn deleted(&self) -> bool {
        self.deleted
    }

    fn to_values(&self) -> Vec<CellValue> {
        vec![
            opt_text(self.name.as_ref()),
            text(&self.device_id),
            text(&self.device_name),
            CellValue::Int(self.created_at_ms),
            CellValue::Int(self.updated_at_ms),
            CellValue::Int(self.live.into()),
            self.active_item_id.map_or(CellValue::Null, id),
            text(self.loop_mode.as_str()),
            self.source_playlist_id.map_or(CellValue::Null, id),
        ]
    }

    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            name: row.get("name")?,
            device_id: row.get("device_id")?,
            device_name: row.get("device_name")?,
            created_at_ms: row.get("created_at_ms")?,
            updated_at_ms: row.get("updated_at_ms")?,
            live: row.get("live")?,
            active_item_id: row.get("active_item_id")?,
            loop_mode: LoopMode::from(row.get::<_, String>("loop_mode")?),
            source_playlist_id: row.get("source_playlist_id")?,
            deleted: row.get("deleted")?,
        })
    }
}

impl LibraryEntity for QueueItem {
    const TABLE: &'static str = "queue_items";
    const LABEL: &'static str = "queue item";
    const COLUMNS: &'static [ColumnSpec] = &[
        ColumnSpec::required("queue_id", Kind::Id),
        ColumnSpec::required("recording_id", Kind::Id),
        ColumnSpec::required("position", Kind::Real),
        ColumnSpec::required("added_at_ms", Kind::I64),
    ];
    const ORDER_BY: &'static str = "position, id";

    fn id(&self) -> EntityId {
        self.id
    }

    fn deleted(&self) -> bool {
        self.deleted
    }

    fn to_values(&self) -> Vec<CellValue> {
        vec![
            id(self.queue_id),
            id(self.recording_id),
            CellValue::Real(self.position),
            CellValue::Int(self.added_at_ms),
        ]
    }

    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            queue_id: row.get("queue_id")?,
            recording_id: row.get("recording_id")?,
            position: row.get("position")?,
            added_at_ms: row.get("added_at_ms")?,
            deleted: row.get("deleted")?,
        })
    }
}
