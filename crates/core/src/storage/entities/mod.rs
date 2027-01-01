//! Explicit mapping between model types, sync cells and table rows.

mod albums;
mod catalog;
mod external_id;
mod files;
mod lists;
mod personal;
mod settings;

use rusqlite::Row;

use super::projector::{ColumnProjector, ColumnSpec};
use crate::model::{
    Artist, ArtistAlias, AudioAsset, Composer, EntityId, EntityKind, ExternalId, FileLocation,
    InboxItem, LibrarySetting, Mbid, PairedDevice, Playlist, PlaylistItem, Queue, QueueItem,
    Recording, Release, ReleaseGroup, ReleaseGroupComposer, ReleaseGroupContributor, Track,
};
use crate::sync::CellValue;

/// A model type stored in its own domain table.
pub trait LibraryEntity: Sized {
    /// Domain table, also the `table_name` of its cells.
    const TABLE: &'static str;
    /// Human-readable name used in errors.
    const LABEL: &'static str;
    const COLUMNS: &'static [ColumnSpec];
    const ORDER_BY: &'static str;

    fn id(&self) -> EntityId;
    fn deleted(&self) -> bool;
    /// One value per entry of `COLUMNS`, in the same order.
    fn to_values(&self) -> Vec<CellValue>;
    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self>;
}

/// Entities known to online catalogs, by MBID or any other external id.
pub trait MbidEntity: LibraryEntity {
    const KIND: EntityKind;
}

/// Entities with a full-text index named `<TABLE>_fts`.
pub trait SearchableEntity: LibraryEntity {}

fn projector<E: LibraryEntity>() -> ColumnProjector {
    ColumnProjector::new(E::TABLE, E::COLUMNS)
}

pub(super) fn projectors() -> [ColumnProjector; 19] {
    [
        projector::<Artist>(),
        projector::<ArtistAlias>(),
        projector::<ReleaseGroup>(),
        projector::<Release>(),
        projector::<Recording>(),
        projector::<Track>(),
        projector::<InboxItem>(),
        projector::<PairedDevice>(),
        projector::<AudioAsset>(),
        projector::<FileLocation>(),
        projector::<ExternalId>(),
        projector::<Composer>(),
        projector::<ReleaseGroupComposer>(),
        projector::<ReleaseGroupContributor>(),
        projector::<Playlist>(),
        projector::<PlaylistItem>(),
        projector::<Queue>(),
        projector::<QueueItem>(),
        projector::<LibrarySetting>(),
    ]
}

fn text(value: &str) -> CellValue {
    CellValue::Text(value.to_string())
}

fn opt_text(value: Option<&String>) -> CellValue {
    value.map_or(CellValue::Null, |v| text(v))
}

fn id(value: EntityId) -> CellValue {
    CellValue::Blob(value.as_uuid().into_bytes().to_vec())
}

fn mbid(value: Option<Mbid>) -> CellValue {
    value.map_or(CellValue::Null, |v| CellValue::Text(v.to_string()))
}
