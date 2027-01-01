//! Starting, resuming and deleting queues.

use serde::Deserialize;

use super::{QueueDetails, QueueSummary};
use crate::config::PlaybackConfig;
use crate::error::{DsotError, Result};
use crate::model::{EntityId, Playlist, Queue, QueueItem, Recording, Release, ReleaseGroup};
use crate::storage::library::LibraryService;
use crate::storage::writes::Batch;

/// The device that starts a queue.
#[derive(Debug, Clone)]
pub struct QueueOwner {
    pub device_id: String,
    pub device_name: String,
}

/// What to play: exactly one of `recordings` and the ids below it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StartQueueRequest {
    pub recordings: Vec<EntityId>,
    pub release_id: Option<EntityId>,
    /// Plays the edition that opens for the album, or else the oldest one.
    pub album_id: Option<EntityId>,
    pub playlist_id: Option<EntityId>,
    /// Where to start. By default with the first item that has a file.
    pub start_recording_id: Option<EntityId>,
    /// Like `start_recording_id`, for recordings that are in there twice.
    pub start_index: Option<usize>,
    /// By default that of the album, playlist or first recording.
    pub name: Option<String>,
}

struct Source {
    name: String,
    recordings: Vec<EntityId>,
}

impl LibraryService<'_> {
    /// Create a queue that this device uses from now on. Its last one is kept,
    /// unless it is so short that it is not worth it.
    pub fn start_queue(
        &mut self,
        request: StartQueueRequest,
        owner: QueueOwner,
        limits: PlaybackConfig,
    ) -> Result<QueueDetails> {
        let source = self.source_of(&request)?;
        let now = self.now_ms();
        let id = EntityId::new();
        let items: Vec<QueueItem> = self.new_items(id, &source.recordings)?;
        let first = self.first_to_play(&request, &source.recordings)?;
        let queue = Queue {
            id,
            name: Some(request.name.unwrap_or(source.name)),
            device_id: owner.device_id,
            device_name: owner.device_name,
            created_at_ms: now,
            updated_at_ms: now,
            live: true,
            active_item_id: Some(items[first].id),
            loop_mode: Default::default(),
            source_playlist_id: request.playlist_id,
            deleted: false,
        };
        let mut batch = Batch::default();
        self.leave_queue(&mut batch, &queue.device_id, limits)?;
        batch.put(self, &queue)?;
        self.arrange(&mut batch, items)?;
        self.save(batch)?;
        self.store.set_active_queue_id(Some(id))?;
        self.queue_details(id)
    }

    fn source_of(&self, request: &StartQueueRequest) -> Result<Source> {
        let ids = [request.release_id, request.album_id, request.playlist_id];
        let given = ids.iter().flatten().count() + usize::from(!request.recordings.is_empty());
        if given != 1 {
            let message = "choose either recordings, a release, an album or a playlist to play";
            return Err(DsotError::InvalidInput(message.to_string()));
        }
        let source = if let Some(id) = request.release_id {
            self.release_source(id)?
        } else if let Some(id) = request.album_id {
            self.album_source(id)?
        } else if let Some(id) = request.playlist_id {
            Source {
                name: self.require::<Playlist>(id)?.name,
                recordings: self.recordings_in_playlist(id)?,
            }
        } else {
            Source {
                name: self.require::<Recording>(request.recordings[0])?.title,
                recordings: request.recordings.clone(),
            }
        };
        if source.recordings.is_empty() {
            let message = format!("there is nothing to play in \"{}\"", source.name);
            return Err(DsotError::InvalidInput(message));
        }
        Ok(source)
    }

    fn release_source(&self, id: EntityId) -> Result<Source> {
        Ok(Source {
            name: self.require::<Release>(id)?.title,
            recordings: self.recordings_on_release(id)?,
        })
    }

    fn album_source(&self, id: EntityId) -> Result<Source> {
        let group: ReleaseGroup = self.require(id)?;
        let opens = self.album(id)?.and_then(|album| album.effective_release_id);
        let edition = match opens {
            Some(release) => Some(release),
            None => self.editions_of(id)?.first().map(|release| release.id),
        };
        let recordings = edition.map(|release| self.recordings_on_release(release));
        Ok(Source {
            name: group.title,
            recordings: recordings.transpose()?.unwrap_or_default(),
        })
    }

    /// In the order of the tracks.
    pub fn recordings_on_release(&self, id: EntityId) -> Result<Vec<EntityId>> {
        self.require::<Release>(id)?;
        let mut found = Vec::new();
        for track in self.tracks_of(id)? {
            if self.get::<Recording>(track.recording_id)?.is_some() {
                found.push(track.recording_id);
            }
        }
        Ok(found)
    }

    fn first_to_play(&self, request: &StartQueueRequest, recordings: &[EntityId]) -> Result<usize> {
        let outside = || DsotError::InvalidInput("this is not where it can start".to_string());
        if let Some(index) = request.start_index {
            let is_same = request
                .start_recording_id
                .is_none_or(|id| recordings.get(index) == Some(&id));
            let is_valid = index < recordings.len() && is_same;
            return is_valid.then_some(index).ok_or_else(outside);
        }
        if let Some(id) = request.start_recording_id {
            let index = recordings.iter().position(|other| *other == id);
            return index.ok_or_else(outside);
        }
        for (index, id) in recordings.iter().enumerate() {
            if self.playable_asset_of(*id)?.is_some() {
                return Ok(index);
            }
        }
        Ok(0)
    }

    /// Go on with a queue, also with one of another device.
    pub fn resume_queue(&mut self, id: EntityId) -> Result<QueueDetails> {
        let details = self.queue_details(id)?;
        let mut queue: Queue = self.require(id)?;
        let mut batch = Batch::default();
        if let Some(mut old) = self.own_queue()?
            && old.id != id
        {
            old.live = false;
            batch.put(self, &old)?;
        }
        queue.live = true;
        queue.active_item_id = details.queue.active_item_id;
        queue.updated_at_ms = self.now_ms();
        batch.put(self, &queue)?;
        self.save(batch)?;
        self.store.set_active_queue_id(Some(id))?;
        self.queue_details(id)
    }

    pub fn delete_queue(&mut self, id: EntityId) -> Result<()> {
        self.delete::<Queue>(id)?;
        if self.store.active_queue_id()? == Some(id) {
            self.store.set_active_queue_id(None)?;
        }
        Ok(())
    }

    /// This device starts another queue: give up its current one, and delete
    /// those that are not worth keeping.
    fn leave_queue(
        &self,
        batch: &mut Batch,
        device_id: &str,
        limits: PlaybackConfig,
    ) -> Result<()> {
        let own = self.store.active_queue_id()?;
        let queues = self.list_queue_summaries()?;
        let total = queues.len() + 1;
        let (used, mut unused): (Vec<_>, Vec<_>) = queues
            .into_iter()
            .partition(|summary| summary.queue.live && own != Some(summary.queue.id));
        let is_short = |summary: &QueueSummary| {
            let min_ms = limits.queue_prune_min_duration_secs.saturating_mul(1000);
            // The device that started it may still play it.
            let is_shared = own == Some(summary.queue.id) && summary.queue.device_id != device_id;
            !is_shared
                && summary.total_duration_ms < min_ms
                && limits.queue_prune_min_tracks > 0
                && summary.track_count <= limits.queue_prune_min_tracks
        };
        let mut deleted: Vec<QueueSummary> = unused.extract_if(.., |s| is_short(s)).collect();
        // The one changed last is first.
        let max = match limits.queue_max_saved {
            0 => total,
            max => max,
        };
        let kept = unused.len().min(max.saturating_sub(used.len() + 1));
        deleted.extend(unused.split_off(kept));
        for summary in deleted {
            batch.delete::<Queue>(summary.queue.id);
        }
        for summary in unused {
            if own == Some(summary.queue.id) {
                let queue = Queue {
                    live: false,
                    ..summary.queue
                };
                batch.put(self, &queue)?;
            }
        }
        Ok(())
    }
}
