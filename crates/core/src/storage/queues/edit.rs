//! Changing what is in a queue. The item that is played never stops for that.

use std::collections::HashMap;

use super::QueueDetails;
use crate::error::{DsotError, Result};
use crate::model::{EntityId, LoopMode, Playlist, Queue, QueueItem, positions_between};
use crate::storage::library::LibraryService;
use crate::storage::playlists::PlaylistDetails;
use crate::storage::writes::Batch;

/// The state before an edit.
struct Editing {
    queue: Queue,
    items: Vec<QueueItem>,
    /// Index of the active item, unless there are no items.
    active: Option<usize>,
}

impl LibraryService<'_> {
    fn edit_queue(
        &mut self,
        id: EntityId,
        edit: impl FnOnce(&Self, &mut Batch, &mut Editing) -> Result<()>,
    ) -> Result<QueueDetails> {
        let queue: Queue = self.require(id)?;
        let items: Vec<QueueItem> = self.items_in(id)?;
        let places: Vec<_> = items.iter().map(|item| (item.position, item.id)).collect();
        let active = self.active_index(&queue, &places)?;
        let mut editing = Editing {
            queue,
            items,
            active,
        };
        let before = editing.queue.clone();
        let mut batch = Batch::default();
        edit(self, &mut batch, &mut editing)?;
        if !batch.is_empty() || before != editing.queue {
            editing.queue.updated_at_ms = self.now_ms();
            batch.put(self, &editing.queue)?;
            self.save(batch)?;
        }
        self.queue_details(id)
    }

    /// Put recordings after the active item if they are `next`, or else at the
    /// end.
    pub fn add_to_queue(
        &mut self,
        id: EntityId,
        recordings: &[EntityId],
        next: bool,
    ) -> Result<QueueDetails> {
        self.edit_queue(id, |library, batch, editing| {
            let new = library.new_items::<QueueItem>(id, recordings)?;
            let index = match editing.active {
                Some(active) if next => active + 1,
                _ => editing.items.len(),
            };
            if editing.active.is_none() {
                editing.queue.active_item_id = new.first().map(|item| item.id);
            }
            library.insert_items(batch, &editing.items, index, new)
        })
    }

    /// Without the active item, the next one is active, or else the one before.
    pub fn remove_queue_item(&mut self, id: EntityId, item: EntityId) -> Result<QueueDetails> {
        self.edit_queue(id, |library, batch, editing| {
            let index = library.index_in(&editing.items, id, item)?;
            editing.items.remove(index);
            if editing.active == Some(index) {
                let others = &editing.items;
                let active = others.get(index).or_else(|| others.last());
                editing.queue.active_item_id = active.map(|item| item.id);
            }
            batch.delete::<QueueItem>(item);
            Ok(())
        })
    }

    /// An index after the end is the last one.
    pub fn reorder_queue_item(
        &mut self,
        id: EntityId,
        item: EntityId,
        new_index: usize,
    ) -> Result<QueueDetails> {
        self.edit_queue(id, |library, batch, _| {
            library.move_item::<QueueItem>(batch, id, item, new_index)
        })
    }

    /// Put everything after the active item in a random order, for good.
    pub fn shuffle_queue(&mut self, id: EntityId) -> Result<QueueDetails> {
        self.edit_queue(id, |library, batch, editing| {
            let played = editing.active.map_or(0, |active| active + 1);
            let mut upcoming = editing.items.split_off(played);
            shuffle(&mut upcoming)?;
            let active = editing.items.last().map(|item| item.position);
            match positions_between(active, None, upcoming.len()) {
                Some(positions) => {
                    for (item, position) in upcoming.into_iter().zip(positions) {
                        batch.put(library, &QueueItem { position, ..item })?;
                    }
                    Ok(())
                }
                None => {
                    let played = std::mem::take(&mut editing.items);
                    library.arrange(batch, played.into_iter().chain(upcoming).collect())
                }
            }
        })
    }

    pub fn set_queue_loop(&mut self, id: EntityId, mode: LoopMode) -> Result<QueueDetails> {
        if let LoopMode::Custom(mode) = mode {
            return Err(DsotError::InvalidInput(format!(
                "\"{mode}\" is not a way to loop; use off, queue or track"
            )));
        }
        self.edit_queue(id, |_, _, editing| {
            editing.queue.loop_mode = mode;
            Ok(())
        })
    }

    /// Make a queue the same as a playlist is now. The active item stays, and
    /// is put first if its recording is not in the playlist.
    pub fn sync_queue_to_playlist(
        &mut self,
        id: EntityId,
        playlist: EntityId,
    ) -> Result<QueueDetails> {
        let wanted = self.recordings_in_playlist(playlist)?;
        if wanted.is_empty() {
            let name = self.require::<Playlist>(playlist)?.name;
            let message = format!("the playlist \"{name}\" is empty");
            return Err(DsotError::InvalidInput(message));
        }
        self.edit_queue(id, |library, batch, editing| {
            let mut old = std::mem::take(&mut editing.items);
            let active = editing.active.map(|index| old.remove(index));
            let slot = active.as_ref().and_then(|active| {
                let mut wanted = wanted.iter();
                wanted.position(|recording| *recording == active.recording_id)
            });
            // Others are used again too, so that there is less to sync.
            let mut reusable: HashMap<EntityId, Vec<QueueItem>> = HashMap::new();
            for item in old.into_iter().rev() {
                reusable.entry(item.recording_id).or_default().push(item);
            }
            let new = library.new_items::<QueueItem>(id, &wanted)?;
            let mut items: Vec<QueueItem> = Vec::with_capacity(new.len() + 1);
            if slot.is_none() {
                items.extend(active.clone());
            }
            for (index, item) in new.into_iter().enumerate() {
                let kept = match &active {
                    Some(active) if slot == Some(index) => Some(active.clone()),
                    _ => reusable.get_mut(&item.recording_id).and_then(Vec::pop),
                };
                items.push(kept.unwrap_or(item));
            }
            for item in reusable.into_values().flatten() {
                batch.delete::<QueueItem>(item.id);
            }
            editing.queue.active_item_id = active.or_else(|| items.first().cloned()).map(|i| i.id);
            editing.queue.source_playlist_id = Some(playlist);
            library.arrange(batch, items)
        })
    }

    pub fn save_queue_as_playlist(&mut self, id: EntityId, name: &str) -> Result<PlaylistDetails> {
        self.require::<Queue>(id)?;
        let items: Vec<QueueItem> = self.items_in(id)?;
        let recordings: Vec<_> = items.iter().map(|item| item.recording_id).collect();
        let playlist = Playlist::new(name, self.now_ms());
        self.create_playlist(&playlist, &recordings)
    }
}

/// Every order is equally likely.
fn shuffle<T>(items: &mut [T]) -> Result<()> {
    for last in (1..items.len()).rev() {
        let random = getrandom::u64().map_err(|error| DsotError::Aborted(error.to_string()))?;
        let choices = last as u64 + 1;
        let index = usize::try_from(random % choices).unwrap_or(0);
        items.swap(last, index);
    }
    Ok(())
}
