use rusqlite::Row;

use super::{LibraryEntity, id, text};
use crate::model::{AudioAsset, AudioCodec, BackendKind, EntityId, FileLocation};
use crate::storage::projector::{ColumnKind as Kind, ColumnSpec};
use crate::sync::CellValue;

/// Values beyond `i64` do not occur and are treated as unknown.
fn number<T: TryInto<i64>>(value: Option<T>) -> CellValue {
    value
        .and_then(|n| n.try_into().ok())
        .map_or(CellValue::Null, CellValue::Int)
}

impl LibraryEntity for AudioAsset {
    const TABLE: &'static str = "audio_assets";
    const LABEL: &'static str = "audio asset";
    const COLUMNS: &'static [ColumnSpec] = &[
        ColumnSpec::required("blake3", Kind::Blake3),
        ColumnSpec::optional("recording_id", Kind::Id),
        ColumnSpec::required("codec", Kind::Text),
        ColumnSpec::optional("bitrate_kbps", Kind::U32),
        ColumnSpec::optional("sample_rate_hz", Kind::U32),
        ColumnSpec::optional("channels", Kind::U16),
        ColumnSpec::optional("duration_ms", Kind::U64),
        ColumnSpec::required("byte_size", Kind::U64),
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
            text(&self.blake3),
            self.recording_id.map_or(CellValue::Null, id),
            text(self.codec.as_str()),
            number(self.bitrate_kbps),
            number(self.sample_rate_hz),
            number(self.channels),
            number(self.duration_ms),
            number(Some(self.byte_size)),
        ]
    }

    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            blake3: row.get("blake3")?,
            recording_id: row.get("recording_id")?,
            codec: AudioCodec::from(row.get::<_, String>("codec")?),
            bitrate_kbps: row.get("bitrate_kbps")?,
            sample_rate_hz: row.get("sample_rate_hz")?,
            channels: row.get("channels")?,
            duration_ms: row.get("duration_ms")?,
            byte_size: row.get("byte_size")?,
            deleted: row.get("deleted")?,
        })
    }
}

impl LibraryEntity for FileLocation {
    const TABLE: &'static str = "file_locations";
    const LABEL: &'static str = "file location";
    const COLUMNS: &'static [ColumnSpec] = &[
        ColumnSpec::required("asset_id", Kind::Id),
        ColumnSpec::required("backend_kind", Kind::Text),
        ColumnSpec::required("backend_ref", Kind::Text),
        ColumnSpec::required("locator", Kind::Text),
    ];
    const ORDER_BY: &'static str = "id";

    fn id(&self) -> EntityId {
        self.id
    }

    fn deleted(&self) -> bool {
        self.deleted
    }

    fn to_values(&self) -> Vec<CellValue> {
        vec![
            id(self.asset_id),
            text(self.backend_kind.as_str()),
            text(&self.backend_ref),
            text(&self.locator),
        ]
    }

    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            asset_id: row.get("asset_id")?,
            backend_kind: BackendKind::from(row.get::<_, String>("backend_kind")?),
            backend_ref: row.get("backend_ref")?,
            locator: row.get("locator")?,
            deleted: row.get("deleted")?,
        })
    }
}
