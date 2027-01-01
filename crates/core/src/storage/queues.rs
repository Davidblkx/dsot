//! Queues: what devices play, kept and shared between them.
//!
//! Which queue this device uses is not synced, so several devices can use the
//! same one, or each its own.

mod edit;
mod start;

use serde::{Deserialize, Serialize};

use super::entities::LibraryEntity;
use super::library::LibraryService;
use super::lists::{QueueItemDetails, totals};
use super::{DsotStore, migrations};
use crate::error::Result;
use crate::model::{EntityId, LoopMode, Queue, QueueItem};
pub use start::{QueueOwner, StartQueueRequest};

pub(super) const ACTIVE_QUEUE_KEY: &str = "active_queue_id";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct QueueSummary {
    #[serde(flatten)]
    pub queue: Queue,
    pub track_count: usize,
    pub total_duration_ms: u64,
    /// Whether this device uses it.
    pub is_active_here: bool,
    pub active_track_title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct QueueDetails {
    /// The active item is always one of `items`, unless there are none.
    #[serde(flatten)]
    pub queue: Queue,
    pub is_active_here: bool,
    pub items: Vec<QueueItemDetails>,
}

impl QueueDetails {
    pub fn active_item(&self) -> Option<&QueueItemDetails> {
        let active = self.queue.active_item_id?;
        self.items.iter().find(|item| item.id == active)
    }
}

/// How to get from one item to the next or previous one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct QueueStep {
    /// The item that was played, if it may no longer be the active one. It can
    /// be removed already.
    pub from: Option<EntityId>,
    /// It was played to its end. Only then, [`LoopMode::Track`] repeats it.
    pub ended: bool,
}

impl DsotStore {
    /// The queue that this device uses. Not synced, and it may be deleted.
    pub(super) fn active_queue_id(&self) -> Result<Option<EntityId>> {
        migrations::meta_parsed(&self.conn, ACTIVE_QUEUE_KEY)
    }

    pub(super) fn set_active_queue_id(&mut self, id: Option<EntityId>) -> Result<()> {
        match id {
            Some(id) => migrations::set_meta(&self.conn, ACTIVE_QUEUE_KEY, &id.to_string()),
            None => migrations::remove_meta(&self.conn, ACTIVE_QUEUE_KEY),
        }
    }
}

impl LibraryService<'_> {
    /// The queue that this device uses.
    pub fn active_queue(&self) -> Result<Option<QueueDetails>> {
        match self.own_queue()? {
            Some(queue) => self.queue_details(queue.id).map(Some),
            None => Ok(None),
        }
    }

    fn own_queue(&self) -> Result<Option<Queue>> {
        match self.store.active_queue_id()? {
            Some(id) => self.get(id),
            None => Ok(None),
        }
    }

    /// The queues of all devices, the one changed last first.
    pub fn list_queue_summaries(&self) -> Result<Vec<QueueSummary>> {
        let own = self.store.active_queue_id()?;
        let sql = format!(
            "SELECT q.*, COALESCE(n.tracks, 0) AS tracks, COALESCE(n.duration, 0) AS duration,
                    r.title AS active_title
             FROM queues q LEFT JOIN ({}) n ON n.list = q.id
             LEFT JOIN queue_items i ON i.id = q.active_item_id AND i.deleted = 0
             LEFT JOIN recordings r ON r.id = i.recording_id AND r.deleted = 0
             WHERE q.deleted = 0 ORDER BY q.updated_at_ms DESC, q.id DESC",
            totals::<QueueItem>()
        );
        let mut statement = self.store.conn.prepare_cached(&sql)?;
        let rows = statement.query_map([], |row| {
            let queue = Queue::from_row(row)?;
            Ok(QueueSummary {
                track_count: row.get("tracks")?,
                total_duration_ms: row.get::<_, i64>("duration")?.unsigned_abs(),
                is_active_here: own == Some(queue.id),
                active_track_title: row.get("active_title")?,
                queue,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn queue_details(&self, id: EntityId) -> Result<QueueDetails> {
        let mut queue: Queue = self.require(id)?;
        let items = self.item_details::<QueueItem>(id)?;
        let places: Vec<_> = items.iter().map(|item| (item.position, item.id)).collect();
        let active = self.active_index(&queue, &places)?;
        queue.active_item_id = active.map(|index| items[index].id);
        Ok(QueueDetails {
            is_active_here: self.store.active_queue_id()? == Some(id),
            queue,
            items,
        })
    }

    /// Which item is active. If it was deleted, that is the one after it, or
    /// else the last one.
    fn active_index(&self, queue: &Queue, items: &[(f64, EntityId)]) -> Result<Option<usize>> {
        if items.is_empty() {
            return Ok(None);
        }
        let Some(active) = queue.active_item_id else {
            return Ok(Some(0));
        };
        if let Some(index) = items.iter().position(|(_, id)| *id == active) {
            return Ok(Some(index));
        }
        let next = self.index_after(queue.id, active, items)?;
        Ok(Some(next.unwrap_or(0).min(items.len() - 1)))
    }

    /// Index of the first item after one that may be deleted. `None` if it
    /// never was in this queue.
    fn index_after(
        &self,
        queue: EntityId,
        item: EntityId,
        items: &[(f64, EntityId)],
    ) -> Result<Option<usize>> {
        let item: Option<QueueItem> = self
            .select("id = ?1 AND queue_id = ?2", &[&item, &queue])?
            .pop();
        Ok(item.map(|item| {
            let place = (item.position, item.id);
            items.partition_point(|other| *other <= place)
        }))
    }

    pub fn next_queue_item(
        &mut self,
        id: EntityId,
        step: QueueStep,
    ) -> Result<Option<QueueItemDetails>> {
        self.step_queue(id, step, true)
    }

    /// At the start of a queue that does not loop, this is the first item.
    pub fn previous_queue_item(
        &mut self,
        id: EntityId,
        step: QueueStep,
    ) -> Result<Option<QueueItemDetails>> {
        self.step_queue(id, step, false)
    }

    /// Only stops at items that have a file.
    fn step_queue(
        &mut self,
        id: EntityId,
        step: QueueStep,
        forward: bool,
    ) -> Result<Option<QueueItemDetails>> {
        let details = self.queue_details(id)?;
        let places: Vec<_> = details.items.iter().map(|i| (i.position, i.id)).collect();
        let from = step.from.or(details.queue.active_item_id);
        // The items before and after the current one, which may be gone.
        let (mut before, mut after) = (0, 0);
        if let Some(from) = from {
            after = self.index_after(id, from, &places)?.unwrap_or(0);
            let is_here = after > 0 && places[after - 1].1 == from;
            before = after - usize::from(is_here);
        }
        let loops = details.queue.loop_mode.clone();
        let current = before..after;
        let mut order: Vec<usize> = Vec::new();
        if forward {
            if step.ended && loops == LoopMode::Track {
                order.extend(current.start..current.end);
            }
            order.extend(after..places.len());
            if matches!(loops, LoopMode::Queue | LoopMode::Track) {
                order.extend(0..after);
            }
        } else {
            order.extend((0..before).rev());
            if matches!(loops, LoopMode::Queue | LoopMode::Track) {
                order.extend((after..places.len()).rev());
            }
            order.extend(current);
        }
        let playable = |index: &usize| details.items[*index].playable_asset_id.is_some();
        let Some(index) = order.into_iter().find(playable) else {
            return Ok(None);
        };
        let item = details.items[index].clone();
        self.set_active_queue_item(id, item.id)?;
        Ok(Some(item))
    }

    /// Play this item of a queue.
    pub fn set_active_queue_item(&mut self, id: EntityId, item: EntityId) -> Result<Queue> {
        let mut queue: Queue = self.require(id)?;
        let items: Vec<QueueItem> = self.items_in(id)?;
        self.index_in(&items, id, item)?;
        // Another device may have left the queue that this one still plays.
        let is_live = queue.live || self.store.active_queue_id()? == Some(id);
        if queue.active_item_id != Some(item) || queue.live != is_live {
            queue.active_item_id = Some(item);
            queue.live = is_live;
            queue.updated_at_ms = self.now_ms();
            self.put(&queue)?;
        }
        Ok(queue)
    }
}

#[cfg(test)]
mod tests;
