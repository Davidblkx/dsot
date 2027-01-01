use rusqlite::Row;

use super::{LibraryEntity, MbidEntity, SearchableEntity, id, mbid, opt_text, text};
use crate::model::{Artist, ArtistAlias, EntityId, EntityKind, Recording, Track};
use crate::storage::projector::{ColumnKind as Kind, ColumnSpec};
use crate::sync::CellValue;

impl MbidEntity for Artist {
    const KIND: EntityKind = EntityKind::Artist;
}
impl MbidEntity for Recording {
    const KIND: EntityKind = EntityKind::Recording;
}
impl MbidEntity for Track {
    const KIND: EntityKind = EntityKind::Track;
}

impl SearchableEntity for Artist {}
impl SearchableEntity for Recording {}
impl SearchableEntity for Track {}

impl LibraryEntity for Artist {
    const TABLE: &'static str = "artists";
    const LABEL: &'static str = "artist";
    const COLUMNS: &'static [ColumnSpec] = &[
        ColumnSpec::optional("mbid", Kind::Mbid),
        ColumnSpec::required("name", Kind::Text),
        ColumnSpec::optional("sort_name", Kind::Text),
        ColumnSpec::optional("disambiguation", Kind::Text),
    ];
    const ORDER_BY: &'static str = "COALESCE(sort_name, name) COLLATE NOCASE, id";

    fn id(&self) -> EntityId {
        self.id
    }

    fn deleted(&self) -> bool {
        self.deleted
    }

    fn to_values(&self) -> Vec<CellValue> {
        vec![
            mbid(self.mbid),
            text(&self.name),
            opt_text(self.sort_name.as_ref()),
            opt_text(self.disambiguation.as_ref()),
        ]
    }

    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            mbid: row.get("mbid")?,
            name: row.get("name")?,
            sort_name: row.get("sort_name")?,
            disambiguation: row.get("disambiguation")?,
            deleted: row.get("deleted")?,
        })
    }
}

impl LibraryEntity for ArtistAlias {
    const TABLE: &'static str = "artist_aliases";
    const LABEL: &'static str = "artist alias";
    const COLUMNS: &'static [ColumnSpec] = &[
        ColumnSpec::required("artist_id", Kind::Id),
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
        vec![id(self.artist_id), text(&self.name)]
    }

    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            artist_id: row.get("artist_id")?,
            name: row.get("name")?,
            deleted: row.get("deleted")?,
        })
    }
}

impl LibraryEntity for Recording {
    const TABLE: &'static str = "recordings";
    const LABEL: &'static str = "recording";
    const COLUMNS: &'static [ColumnSpec] = &[
        ColumnSpec::optional("mbid", Kind::Mbid),
        ColumnSpec::required("title", Kind::Text),
        ColumnSpec::optional("duration_ms", Kind::U64),
        ColumnSpec::optional("isrc", Kind::Text),
        ColumnSpec::optional("artist_id", Kind::Id),
    ];
    const ORDER_BY: &'static str = "title COLLATE NOCASE, id";

    fn id(&self) -> EntityId {
        self.id
    }

    fn deleted(&self) -> bool {
        self.deleted
    }

    fn to_values(&self) -> Vec<CellValue> {
        let duration = self.duration_ms.and_then(|ms| i64::try_from(ms).ok());
        vec![
            mbid(self.mbid),
            text(&self.title),
            duration.map_or(CellValue::Null, CellValue::Int),
            opt_text(self.isrc.as_ref()),
            self.artist_id.map_or(CellValue::Null, id),
        ]
    }

    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            mbid: row.get("mbid")?,
            title: row.get("title")?,
            duration_ms: row
                .get::<_, Option<i64>>("duration_ms")?
                .and_then(|ms| u64::try_from(ms).ok()),
            isrc: row.get("isrc")?,
            artist_id: row.get("artist_id")?,
            deleted: row.get("deleted")?,
        })
    }
}

impl LibraryEntity for Track {
    const TABLE: &'static str = "tracks";
    const LABEL: &'static str = "track";
    const COLUMNS: &'static [ColumnSpec] = &[
        ColumnSpec::optional("mbid", Kind::Mbid),
        ColumnSpec::required("release_id", Kind::Id),
        ColumnSpec::required("recording_id", Kind::Id),
        ColumnSpec::required("disc_number", Kind::U32),
        ColumnSpec::required("position", Kind::U32),
        ColumnSpec::required("title", Kind::Text),
    ];
    const ORDER_BY: &'static str = "release_id, disc_number, position, id";

    fn id(&self) -> EntityId {
        self.id
    }

    fn deleted(&self) -> bool {
        self.deleted
    }

    fn to_values(&self) -> Vec<CellValue> {
        vec![
            mbid(self.mbid),
            id(self.release_id),
            id(self.recording_id),
            CellValue::Int(self.disc_number.into()),
            CellValue::Int(self.position.into()),
            text(&self.title),
        ]
    }

    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            mbid: row.get("mbid")?,
            release_id: row.get("release_id")?,
            recording_id: row.get("recording_id")?,
            disc_number: row.get("disc_number")?,
            position: row.get("position")?,
            title: row.get("title")?,
            deleted: row.get("deleted")?,
        })
    }
}
