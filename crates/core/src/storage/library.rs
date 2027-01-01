//! Typed library operations shared by every frontend.

use std::collections::BTreeSet;

use rusqlite::{OptionalExtension, ToSql};
use serde::Serialize;

use super::DsotStore;
use super::cells;
use super::entities::{LibraryEntity, MbidEntity, SearchableEntity};
use crate::error::{DsotError, Result};
use crate::model::{
    Artist, ArtistAlias, Composer, EntityId, InboxItem, InboxStatus, Mbid, Playlist, Recording,
    Release, ReleaseGroup, Track,
};
use crate::sync::{CellValue, DELETED_COLUMN};

/// Matches per entity type returned by [`LibraryService::search`].
const SEARCH_LIMIT: u32 = 50;

/// Full-text matches grouped by entity type, best first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct SearchResults {
    pub artists: Vec<Artist>,
    pub composers: Vec<Composer>,
    pub release_groups: Vec<ReleaseGroup>,
    pub releases: Vec<Release>,
    pub recordings: Vec<Recording>,
    pub tracks: Vec<Track>,
    pub playlists: Vec<Playlist>,
    pub inbox_items: Vec<InboxItem>,
    /// The recordings among these, or on these tracks, that have a file.
    pub playable_recordings: Vec<EntityId>,
}

/// CRUD and search over the library. Reads never return deleted entities
/// unless the method says so.
pub struct LibraryService<'a> {
    pub(super) store: &'a mut DsotStore,
}

impl<'a> LibraryService<'a> {
    pub(super) fn new(store: &'a mut DsotStore) -> Self {
        Self { store }
    }

    /// Create or update an entity.
    ///
    /// Only fields that differ from the stored ones are written, so edits made
    /// elsewhere to other fields are preserved when devices sync. Deletion is
    /// permanent: saving a deleted entity again fails with `NotFound`.
    pub fn put<E: LibraryEntity>(&mut self, entity: &E) -> Result<()> {
        let changes = self.changes_of(entity)?;
        self.store.write_local(E::TABLE, entity.id(), changes)
    }

    /// Fields that differ from the stored ones.
    pub(super) fn changes_of<E: LibraryEntity>(
        &self,
        entity: &E,
    ) -> Result<Vec<(&'static str, CellValue)>> {
        let stored = cells::row_cells(&self.store.conn, E::TABLE, entity.id())?;
        if stored.get(DELETED_COLUMN) == Some(&CellValue::Int(1)) {
            return Err(not_found::<E>(entity.id()));
        }
        let mut changes: Vec<(&'static str, CellValue)> = E::COLUMNS
            .iter()
            .map(|column| column.name)
            .zip(entity.to_values())
            .filter(|(name, value)| stored.get(*name).unwrap_or(&CellValue::Null) != value)
            .collect();
        if entity.deleted() {
            changes.push((DELETED_COLUMN, CellValue::Int(1)));
        }
        Ok(changes)
    }

    /// Soft-delete an entity. Entities referencing it are left untouched.
    pub fn delete<E: LibraryEntity>(&mut self, id: EntityId) -> Result<()> {
        self.require::<E>(id)?;
        self.store
            .write_local(E::TABLE, id, vec![(DELETED_COLUMN, CellValue::Int(1))])
    }

    pub fn get<E: LibraryEntity>(&self, id: EntityId) -> Result<Option<E>> {
        Ok(self.select("id = ?1 AND deleted = 0", &[&id])?.pop())
    }

    /// Like [`Self::get`], but a missing entity is an error.
    pub fn require<E: LibraryEntity>(&self, id: EntityId) -> Result<E> {
        self.get(id)?.ok_or_else(|| not_found::<E>(id))
    }

    pub fn list<E: LibraryEntity>(&self) -> Result<Vec<E>> {
        self.select("deleted = 0", &[])
    }

    /// Every entity, tombstones included; for diagnostics and tests.
    pub fn list_including_deleted<E: LibraryEntity>(&self) -> Result<Vec<E>> {
        self.select("1", &[])
    }

    /// If several devices imported the same MBID, the oldest entity wins.
    pub fn find_by_mbid<E: MbidEntity>(&self, mbid: Mbid) -> Result<Option<E>> {
        let sql = format!(
            "SELECT * FROM {} WHERE mbid = ?1 AND deleted = 0 ORDER BY id LIMIT 1",
            E::TABLE
        );
        let mut statement = self.store.conn.prepare_cached(&sql)?;
        Ok(statement.query_row([mbid], E::from_row).optional()?)
    }

    pub fn aliases_of(&self, artist_id: EntityId) -> Result<Vec<ArtistAlias>> {
        self.select("artist_id = ?1 AND deleted = 0", &[&artist_id])
    }

    pub fn release_groups_of(&self, artist_id: EntityId) -> Result<Vec<ReleaseGroup>> {
        self.select("artist_id = ?1 AND deleted = 0", &[&artist_id])
    }

    pub fn releases_of(&self, release_group_id: EntityId) -> Result<Vec<Release>> {
        self.select(
            "release_group_id = ?1 AND deleted = 0",
            &[&release_group_id],
        )
    }

    pub fn tracks_of(&self, release_id: EntityId) -> Result<Vec<Track>> {
        self.select("release_id = ?1 AND deleted = 0", &[&release_id])
    }

    /// Inbox items, optionally restricted to one status.
    pub fn inbox(&self, status: Option<&InboxStatus>) -> Result<Vec<InboxItem>> {
        let mut items: Vec<InboxItem> = self.list()?;
        items.retain(|item| status.is_none_or(|wanted| item.status == *wanted));
        Ok(items)
    }

    /// Search all indexed text. Every word must match the start of a word.
    pub fn search(&self, query: &str) -> Result<SearchResults> {
        let Some(query) = fts_query(query) else {
            return Ok(SearchResults::default());
        };
        let recordings: Vec<Recording> = self.search_in(&query)?;
        let tracks: Vec<Track> = self.search_in(&query)?;
        let ids = recordings.iter().map(|recording| recording.id);
        let ids = ids.chain(tracks.iter().map(|track| track.recording_id));
        Ok(SearchResults {
            playable_recordings: self.with_files(ids.collect())?,
            artists: self.search_in(&query)?,
            composers: self.search_in(&query)?,
            release_groups: self.search_in(&query)?,
            releases: self.search_in(&query)?,
            recordings,
            tracks,
            playlists: self.search_in(&query)?,
            inbox_items: self.search_in(&query)?,
        })
    }

    /// Those of the recordings that have a file.
    fn with_files(&self, recordings: BTreeSet<EntityId>) -> Result<Vec<EntityId>> {
        let sql = "SELECT EXISTS (
                       SELECT 1 FROM audio_assets WHERE recording_id = ?1 AND deleted = 0)";
        let mut statement = self.store.conn.prepare_cached(sql)?;
        let mut found = Vec::new();
        for id in recordings {
            if statement.query_row([id], |row| row.get(0))? {
                found.push(id);
            }
        }
        Ok(found)
    }

    fn search_in<E: SearchableEntity>(&self, query: &str) -> Result<Vec<E>> {
        let table = E::TABLE;
        let sql = format!(
            "SELECT t.* FROM {table}_fts JOIN {table} t ON t.seq = {table}_fts.rowid
             WHERE {table}_fts MATCH ?1 AND t.deleted = 0
             ORDER BY {table}_fts.rank LIMIT {SEARCH_LIMIT}"
        );
        let mut statement = self.store.conn.prepare_cached(&sql)?;
        let rows = statement.query_map([query], E::from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(super) fn select<E: LibraryEntity>(
        &self,
        filter: &str,
        params: &[&dyn ToSql],
    ) -> Result<Vec<E>> {
        let sql = format!(
            "SELECT * FROM {} WHERE {filter} ORDER BY {}",
            E::TABLE,
            E::ORDER_BY
        );
        let mut statement = self.store.conn.prepare_cached(&sql)?;
        let rows = statement.query_map(params, E::from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

fn not_found<E: LibraryEntity>(id: EntityId) -> DsotError {
    DsotError::NotFound {
        entity: E::LABEL,
        id: id.to_string(),
    }
}

/// Turn user input into quoted FTS5 prefix terms, so no input is interpreted
/// as query syntax. `None` when there is nothing to search for.
fn fts_query(input: &str) -> Option<String> {
    let terms: Vec<_> = input
        .split_whitespace()
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .map(|word| format!("\"{}\"*", word.replace('"', "\"\"")))
        .collect();
    (!terms.is_empty()).then(|| terms.join(" "))
}

#[cfg(test)]
#[path = "library_tests.rs"]
mod tests;
