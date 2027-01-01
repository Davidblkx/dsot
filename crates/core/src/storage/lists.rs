//! Recordings in an order that the user chose: playlists and queues.

use std::collections::BTreeSet;

use serde::Serialize;

use super::entities::LibraryEntity;
use super::library::LibraryService;
use super::writes::Batch;
use crate::error::{DsotError, Result};
use crate::model::{
    EntityId, PlaylistItem, QueueItem, Recording, positions_between, spaced_positions,
};

/// A recording in a playlist or queue.
pub(super) trait ListItem: LibraryEntity + Clone {
    /// Column with the id of the list.
    const OWNER: &'static str;

    fn create(owner: EntityId, recording: EntityId, now_ms: i64) -> Self;
    fn owner(&self) -> EntityId;
    fn position(&self) -> f64;
    fn moved_to(self, position: f64) -> Self;
}

macro_rules! list_item {
    ($name:ident, $owner:ident) => {
        impl ListItem for $name {
            const OWNER: &'static str = stringify!($owner);

            fn create(owner: EntityId, recording: EntityId, now_ms: i64) -> Self {
                Self::new(owner, recording, 0.0, now_ms)
            }

            fn owner(&self) -> EntityId {
                self.$owner
            }

            fn position(&self) -> f64 {
                self.position
            }

            fn moved_to(self, position: f64) -> Self {
                Self { position, ..self }
            }
        }
    };
}
list_item!(PlaylistItem, playlist_id);
list_item!(QueueItem, queue_id);

/// What to show for a recording in a playlist or queue.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ListItemDetails {
    pub id: EntityId,
    pub recording_id: EntityId,
    pub position: f64,
    pub added_at_ms: i64,
    pub title: String,
    pub artist: Option<String>,
    pub release_id: Option<EntityId>,
    pub release_title: Option<String>,
    pub duration_ms: Option<u64>,
    /// The best file of it, if there is any.
    pub playable_asset_id: Option<EntityId>,
}
pub type PlaylistItemDetails = ListItemDetails;
pub type QueueItemDetails = ListItemDetails;

/// Length of the recording `r`, or else of one of its files.
pub(super) const DURATION: &str = "COALESCE(r.duration_ms, (
    SELECT max(f.duration_ms) FROM audio_assets f WHERE f.recording_id = r.id AND f.deleted = 0))";

/// Number and length of what is in every list of a table, by its id.
pub(super) fn totals<T: ListItem>() -> String {
    format!(
        "SELECT i.{} AS list, count(*) AS tracks, COALESCE(sum({DURATION}), 0) AS duration
         FROM {} i JOIN recordings r ON r.id = i.recording_id AND r.deleted = 0
         WHERE i.deleted = 0 GROUP BY i.{}",
        T::OWNER,
        T::TABLE,
        T::OWNER
    )
}

impl LibraryService<'_> {
    /// In order, without recordings that were deleted.
    pub(super) fn items_in<T: ListItem>(&self, list: EntityId) -> Result<Vec<T>> {
        let filter = format!(
            "{} = ?1 AND deleted = 0
             AND recording_id IN (SELECT id FROM recordings WHERE deleted = 0)",
            T::OWNER
        );
        self.select(&filter, &[&list])
    }

    /// The same items as [`Self::items_in`].
    pub(super) fn item_details<T: ListItem>(&self, list: EntityId) -> Result<Vec<ListItemDetails>> {
        // The release that really has the files is better than a virtual one.
        let sql = format!(
            "SELECT i.id, i.recording_id, i.position, i.added_at_ms, r.title,
                    COALESCE(own.name, main.name) AS artist, x.id AS release_id,
                    x.title AS release_title, {DURATION} AS duration_ms
             FROM {} i JOIN recordings r ON r.id = i.recording_id AND r.deleted = 0
             LEFT JOIN artists own ON own.id = r.artist_id AND own.deleted = 0
             LEFT JOIN releases x ON x.id = (
                 SELECT y.id FROM tracks t
                 JOIN releases y ON y.id = t.release_id AND y.deleted = 0
                 WHERE t.recording_id = r.id AND t.deleted = 0
                 ORDER BY y.derived_from_release_id IS NOT NULL, y.id LIMIT 1)
             LEFT JOIN release_groups g ON g.id = x.release_group_id AND g.deleted = 0
             LEFT JOIN artists main ON main.id = g.artist_id AND main.deleted = 0
             WHERE i.{} = ?1 AND i.deleted = 0 ORDER BY i.position, i.id",
            T::TABLE,
            T::OWNER
        );
        let mut statement = self.store.conn.prepare_cached(&sql)?;
        let rows = statement.query_map([list], |row| {
            let duration: Option<i64> = row.get("duration_ms")?;
            Ok(ListItemDetails {
                id: row.get("id")?,
                recording_id: row.get("recording_id")?,
                position: row.get("position")?,
                added_at_ms: row.get("added_at_ms")?,
                title: row.get("title")?,
                artist: row.get("artist")?,
                release_id: row.get("release_id")?,
                release_title: row.get("release_title")?,
                duration_ms: duration.and_then(|ms| u64::try_from(ms).ok()),
                playable_asset_id: None,
            })
        })?;
        let mut items = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        for item in &mut items {
            item.playable_asset_id = self.playable_asset_of(item.recording_id)?;
        }
        Ok(items)
    }

    /// Where an item of a list is.
    pub(super) fn index_in<T: ListItem>(
        &self,
        items: &[T],
        list: EntityId,
        item: EntityId,
    ) -> Result<usize> {
        let index = items.iter().position(|candidate| candidate.id() == item);
        index
            .filter(|index| items[*index].owner() == list)
            .ok_or_else(|| DsotError::NotFound {
                entity: T::LABEL,
                id: item.to_string(),
            })
    }

    /// New items for recordings that must exist.
    pub(super) fn new_items<T: ListItem>(
        &self,
        list: EntityId,
        recordings: &[EntityId],
    ) -> Result<Vec<T>> {
        for recording in recordings.iter().collect::<BTreeSet<_>>() {
            self.require::<Recording>(*recording)?;
        }
        let now = self.now_ms();
        let create = |recording: &EntityId| T::create(list, *recording, now);
        Ok(recordings.iter().map(create).collect())
    }

    /// Put `new` items before the one at `index`. Only changes others if there
    /// is no room left between them.
    pub(super) fn insert_items<T: ListItem>(
        &self,
        batch: &mut Batch,
        items: &[T],
        index: usize,
        new: Vec<T>,
    ) -> Result<()> {
        let (before, after) = items.split_at(index.min(items.len()));
        let ends = (
            before.last().map(T::position),
            after.first().map(T::position),
        );
        if let Some(positions) = positions_between(ends.0, ends.1, new.len()) {
            for (item, position) in new.into_iter().zip(positions) {
                batch.put(self, &item.moved_to(position))?;
            }
            return Ok(());
        }
        let all = before.iter().cloned().chain(new);
        self.arrange(batch, all.chain(after.iter().cloned()).collect())
    }

    /// Save these items in this order.
    pub(super) fn arrange<T: ListItem>(&self, batch: &mut Batch, items: Vec<T>) -> Result<()> {
        let positions = spaced_positions(items.len());
        for (item, position) in items.into_iter().zip(positions) {
            batch.put(self, &item.moved_to(position))?;
        }
        Ok(())
    }

    /// Move an item, so that it is the one at `index` from then on.
    pub(super) fn move_item<T: ListItem>(
        &self,
        batch: &mut Batch,
        list: EntityId,
        item: EntityId,
        index: usize,
    ) -> Result<()> {
        let mut items: Vec<T> = self.items_in(list)?;
        let old = self.index_in(&items, list, item)?;
        let moved = items.remove(old);
        if index.min(items.len()) == old {
            return Ok(());
        }
        self.insert_items(batch, &items, index, vec![moved])
    }
}
