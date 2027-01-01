//! Albums, their releases and the links to who made them.

use rusqlite::Row;

use super::{LibraryEntity, MbidEntity, SearchableEntity, id, mbid, opt_text, text};
use crate::model::{
    Composer, EntityId, EntityKind, Release, ReleaseGroup, ReleaseGroupComposer,
    ReleaseGroupContributor, ReleaseGroupType,
};
use crate::storage::projector::{ColumnKind as Kind, ColumnSpec};
use crate::sync::CellValue;

impl MbidEntity for ReleaseGroup {
    const KIND: EntityKind = EntityKind::ReleaseGroup;
}
impl MbidEntity for Release {
    const KIND: EntityKind = EntityKind::Release;
}
impl MbidEntity for Composer {
    const KIND: EntityKind = EntityKind::Composer;
}

impl SearchableEntity for ReleaseGroup {}
impl SearchableEntity for Release {}
impl SearchableEntity for Composer {}

impl LibraryEntity for ReleaseGroup {
    const TABLE: &'static str = "release_groups";
    const LABEL: &'static str = "release group";
    const COLUMNS: &'static [ColumnSpec] = &[
        ColumnSpec::optional("mbid", Kind::Mbid),
        ColumnSpec::required("artist_id", Kind::Id),
        ColumnSpec::required("title", Kind::Text),
        ColumnSpec::optional("primary_type", Kind::Text),
        ColumnSpec::optional("first_release_year", Kind::U16),
        ColumnSpec::optional("default_release_id", Kind::Id),
    ];
    const ORDER_BY: &'static str = "title COLLATE NOCASE, id";

    fn id(&self) -> EntityId {
        self.id
    }

    fn deleted(&self) -> bool {
        self.deleted
    }

    fn to_values(&self) -> Vec<CellValue> {
        let year = self.first_release_year.map(i64::from);
        vec![
            mbid(self.mbid),
            id(self.artist_id),
            text(&self.title),
            text(self.primary_type.as_str()),
            year.map_or(CellValue::Null, CellValue::Int),
            self.default_release_id.map_or(CellValue::Null, id),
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
            first_release_year: row.get("first_release_year")?,
            default_release_id: row.get("default_release_id")?,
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
        ColumnSpec::optional("country", Kind::Text),
        ColumnSpec::optional("derived_from_release_id", Kind::Id),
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
            opt_text(self.country.as_ref()),
            self.derived_from_release_id.map_or(CellValue::Null, id),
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
            country: row.get("country")?,
            derived_from_release_id: row.get("derived_from_release_id")?,
            deleted: row.get("deleted")?,
        })
    }
}

impl LibraryEntity for Composer {
    const TABLE: &'static str = "composers";
    const LABEL: &'static str = "composer";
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

impl LibraryEntity for ReleaseGroupComposer {
    const TABLE: &'static str = "release_group_composers";
    const LABEL: &'static str = "album composer";
    const COLUMNS: &'static [ColumnSpec] = &[
        ColumnSpec::required("release_group_id", Kind::Id),
        ColumnSpec::required("composer_id", Kind::Id),
    ];
    const ORDER_BY: &'static str = "id";

    fn id(&self) -> EntityId {
        self.id
    }

    fn deleted(&self) -> bool {
        self.deleted
    }

    fn to_values(&self) -> Vec<CellValue> {
        vec![id(self.release_group_id), id(self.composer_id)]
    }

    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            release_group_id: row.get("release_group_id")?,
            composer_id: row.get("composer_id")?,
            deleted: row.get("deleted")?,
        })
    }
}

impl LibraryEntity for ReleaseGroupContributor {
    const TABLE: &'static str = "release_group_contributors";
    const LABEL: &'static str = "album contributor";
    const COLUMNS: &'static [ColumnSpec] = &[
        ColumnSpec::required("release_group_id", Kind::Id),
        ColumnSpec::required("artist_id", Kind::Id),
    ];
    const ORDER_BY: &'static str = "id";

    fn id(&self) -> EntityId {
        self.id
    }

    fn deleted(&self) -> bool {
        self.deleted
    }

    fn to_values(&self) -> Vec<CellValue> {
        vec![id(self.release_group_id), id(self.artist_id)]
    }

    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            release_group_id: row.get("release_group_id")?,
            artist_id: row.get("artist_id")?,
            deleted: row.get("deleted")?,
        })
    }
}
