use rusqlite::Row;

use super::{LibraryEntity, MbidEntity, SearchableEntity, id, mbid, opt_text, text};
use crate::model::{
    Artist, ArtistAlias, EntityId, EntityKind, Recording, Release, ReleaseGroup, ReleaseGroupType,
    Track,
};
use crate::storage::projector::{ColumnKind as Kind, ColumnSpec};
use crate::sync::CellValue;

impl MbidEntity for Artist {
    const KIND: EntityKind = EntityKind::Artist;
}
impl MbidEntity for ReleaseGroup {
    const KIND: EntityKind = EntityKind::ReleaseGroup;
}
impl MbidEntity for Release {
    const KIND: EntityKind = EntityKind::Release;
}
impl MbidEntity for Recording {
    const KIND: EntityKind = EntityKind::Recording;
}
impl MbidEntity for Track {
    const KIND: EntityKind = EntityKind::Track;
}

impl SearchableEntity for Artist {}
impl SearchableEntity for ReleaseGroup {}
impl SearchableEntity for Release {}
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

impl LibraryEntity for ReleaseGroup {
    const TABLE: &'static str = "release_groups";
    const LABEL: &'static str = "release group";
    const COLUMNS: &'static [ColumnSpec] = &[
        ColumnSpec::optional("mbid", Kind::Mbid),
        ColumnSpec::required("artist_id", Kind::Id),
        ColumnSpec::required("title", Kind::Text),
        ColumnSpec::optional("primary_type", Kind::Text),
    ];
    const ORDER_BY: &'static str = "title COLLATE NOCASE, id";

    fn id(&self) -> EntityId {
        self.id
    }

    fn deleted(&self) -> bool {
        self.deleted
    }

    fn to_values(&self) -> Vec<CellValue> {
        vec![
            mbid(self.mbid),
            id(self.artist_id),
            text(&self.title),
            text(self.primary_type.as_str()),
        ]
    }

    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            mbid: row.get("mbid")?,
            artist_id: row.get("artist_id")?,
            title: row.get("title")?,
            primary_type: row
                .get::<_, Option<String>>("primary_type")?
                .map_or_else(ReleaseGroupType::default, ReleaseGroupType::from),
            deleted: row.get("deleted")?,
        })
    }
}

impl LibraryEntity for Release {
    const TABLE: &'static str = "releases";
    const LABEL: &'static str = "release";
    const COLUMNS: &'static [ColumnSpec] = &[
        ColumnSpec::optional("mbid", Kind::Mbid),
        ColumnSpec::required("release_group_id", Kind::Id),
        ColumnSpec::required("title", Kind::Text),
        ColumnSpec::optional("barcode", Kind::Text),
        ColumnSpec::optional("release_date", Kind::Text),
        ColumnSpec::optional("format", Kind::Text),
        ColumnSpec::optional("label", Kind::Text),
    ];
    const ORDER_BY: &'static str = "title COLLATE NOCASE, release_date, id";

    fn id(&self) -> EntityId {
        self.id
    }

    fn deleted(&self) -> bool {
        self.deleted
    }

    fn to_values(&self) -> Vec<CellValue> {
        vec![
            mbid(self.mbid),
            id(self.release_group_id),
            text(&self.title),
            opt_text(self.barcode.as_ref()),
            opt_text(self.release_date.as_ref()),
            opt_text(self.format.as_ref()),
            opt_text(self.label.as_ref()),
        ]
    }

    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            mbid: row.get("mbid")?,
            release_group_id: row.get("release_group_id")?,
            title: row.get("title")?,
            barcode: row.get("barcode")?,
            release_date: row.get("release_date")?,
            format: row.get("format")?,
            label: row.get("label")?,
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
