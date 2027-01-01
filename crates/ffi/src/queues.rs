use dsot_core::{app, model};

use crate::app::{DsotApp, parse_id};
use crate::error::Result;
use crate::playlists::{ListItem, PlaylistDetails, index, parse_ids};
use crate::records::{convert, count};

/// What comes after the last item of a queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum LoopMode {
    Off,
    Queue,
    /// Every item is repeated until the user goes on.
    Track,
}

impl From<model::LoopMode> for LoopMode {
    fn from(mode: model::LoopMode) -> Self {
        match mode {
            model::LoopMode::Queue => Self::Queue,
            model::LoopMode::Track => Self::Track,
            // A newer version may have others, which do nothing here.
            model::LoopMode::Off | model::LoopMode::Custom(_) => Self::Off,
        }
    }
}

impl From<LoopMode> for model::LoopMode {
    fn from(mode: LoopMode) -> Self {
        match mode {
            LoopMode::Off => Self::Off,
            LoopMode::Queue => Self::Queue,
            LoopMode::Track => Self::Track,
        }
    }
}

/// What a device plays, or played.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Queue {
    pub id: String,
    pub name: Option<String>,
    /// The device that started it.
    pub device_name: String,
    pub updated_at_ms: i64,
    /// Whether a device is using it.
    pub live: bool,
    /// Whether this device uses it.
    pub is_active_here: bool,
    pub loop_mode: LoopMode,
    pub source_playlist_id: Option<String>,
}

fn queue(queue: model::Queue, is_active_here: bool) -> Queue {
    Queue {
        id: queue.id.to_string(),
        name: queue.name,
        device_name: queue.device_name,
        updated_at_ms: queue.updated_at_ms,
        live: queue.live,
        is_active_here,
        loop_mode: queue.loop_mode.into(),
        source_playlist_id: queue.source_playlist_id.map(|id| id.to_string()),
    }
}

/// A queue in a list.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct QueueSummary {
    pub queue: Queue,
    pub track_count: u32,
    pub total_duration_ms: u64,
    pub active_track_title: Option<String>,
}

impl From<app::QueueSummary> for QueueSummary {
    fn from(summary: app::QueueSummary) -> Self {
        Self {
            queue: queue(summary.queue, summary.is_active_here),
            track_count: count(summary.track_count),
            total_duration_ms: summary.total_duration_ms,
            active_track_title: summary.active_track_title,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct QueueDetails {
    pub queue: Queue,
    pub items: Vec<ListItem>,
    /// Always one of `items`, unless there are none.
    pub active_item_id: Option<String>,
}

impl From<app::QueueDetails> for QueueDetails {
    fn from(details: app::QueueDetails) -> Self {
        Self {
            active_item_id: details.queue.active_item_id.map(|id| id.to_string()),
            queue: queue(details.queue, details.is_active_here),
            items: convert(details.items),
        }
    }
}

/// What to play: exactly one of `recording_ids` and the ids below it.
#[derive(Debug, Clone, Default, PartialEq, Eq, uniffi::Record)]
pub struct StartQueueRequest {
    #[uniffi(default = [])]
    pub recording_ids: Vec<String>,
    #[uniffi(default = None)]
    pub release_id: Option<String>,
    /// Plays the edition that opens for the album.
    #[uniffi(default = None)]
    pub album_id: Option<String>,
    #[uniffi(default = None)]
    pub playlist_id: Option<String>,
    /// Where to start. By default with the first item that has a file.
    #[uniffi(default = None)]
    pub start_recording_id: Option<String>,
    #[uniffi(default = None)]
    pub start_index: Option<u32>,
    #[uniffi(default = None)]
    pub name: Option<String>,
}

fn step(from: Option<String>, ended: bool) -> Result<app::QueueStep> {
    let from = from.as_deref().map(parse_id).transpose()?;
    Ok(app::QueueStep { from, ended })
}

#[uniffi::export]
impl DsotApp {
    /// The queues of all devices, the one changed last first.
    pub fn list_queues(&self) -> Result<Vec<QueueSummary>> {
        self.run(self.app.list_queues()).map(convert)
    }

    /// The queue that this device uses.
    pub fn active_queue(&self) -> Result<Option<QueueDetails>> {
        let active = self.run(self.app.active_queue())?;
        Ok(active.map(Into::into))
    }

    pub fn get_queue(&self, id: String) -> Result<QueueDetails> {
        self.run(self.app.queue(parse_id(&id)?)).map(Into::into)
    }

    /// Create a queue that this device uses from now on.
    pub fn start_queue(&self, request: StartQueueRequest) -> Result<QueueDetails> {
        let id = |id: Option<String>| id.as_deref().map(parse_id).transpose();
        let request = app::StartQueueRequest {
            recordings: parse_ids(&request.recording_ids)?,
            release_id: id(request.release_id)?,
            album_id: id(request.album_id)?,
            playlist_id: id(request.playlist_id)?,
            start_recording_id: id(request.start_recording_id)?,
            start_index: request.start_index.map(index),
            name: request.name,
        };
        self.run(self.app.start_queue(request)).map(Into::into)
    }

    /// Play recordings after the current one if they are `next`, or after all
    /// others. Starts a queue if this device has none.
    pub fn enqueue(&self, recording_ids: Vec<String>, next: bool) -> Result<QueueDetails> {
        let recordings = parse_ids(&recording_ids)?;
        let changed = if next {
            self.run(self.app.enqueue_next(recordings))
        } else {
            self.run(self.app.enqueue_end(recordings))
        };
        changed.map(Into::into)
    }

    /// Use a queue on this device, also one that another device started.
    pub fn resume_queue(&self, id: String) -> Result<QueueDetails> {
        self.run(self.app.resume_queue(parse_id(&id)?))
            .map(Into::into)
    }

    pub fn remove_queue_item(&self, id: String, item_id: String) -> Result<QueueDetails> {
        let (id, item) = (parse_id(&id)?, parse_id(&item_id)?);
        self.run(self.app.remove_queue_item(id, item))
            .map(Into::into)
    }

    pub fn reorder_queue_item(
        &self,
        id: String,
        item_id: String,
        new_index: u32,
    ) -> Result<QueueDetails> {
        let (id, item) = (parse_id(&id)?, parse_id(&item_id)?);
        self.run(self.app.reorder_queue_item(id, item, index(new_index)))
            .map(Into::into)
    }

    /// Put everything after the active item in a random order, for good.
    pub fn shuffle_queue(&self, id: String) -> Result<QueueDetails> {
        self.run(self.app.shuffle_queue(parse_id(&id)?))
            .map(Into::into)
    }

    pub fn set_queue_loop(&self, id: String, mode: LoopMode) -> Result<QueueDetails> {
        self.run(self.app.set_queue_loop(parse_id(&id)?, mode.into()))
            .map(Into::into)
    }

    pub fn set_active_queue_item(&self, id: String, item_id: String) -> Result<QueueDetails> {
        let (id, item) = (parse_id(&id)?, parse_id(&item_id)?);
        self.run(self.app.set_active_queue_item(id, item))
            .map(Into::into)
    }

    /// Go to the next item with a file. `from` is the one that was played, and
    /// `ended` tells whether that was until its end. `None` at the end.
    pub fn next_queue_item(
        &self,
        id: String,
        from: Option<String>,
        ended: bool,
    ) -> Result<Option<ListItem>> {
        let next = self.app.next_queue_item(parse_id(&id)?, step(from, ended)?);
        Ok(self.run(next)?.map(Into::into))
    }

    pub fn previous_queue_item(
        &self,
        id: String,
        from: Option<String>,
    ) -> Result<Option<ListItem>> {
        let step = step(from, false)?;
        let previous = self.app.previous_queue_item(parse_id(&id)?, step);
        Ok(self.run(previous)?.map(Into::into))
    }

    /// Replace what is in a queue by a playlist, except for the active item.
    pub fn sync_queue_to_playlist(&self, id: String, playlist_id: String) -> Result<QueueDetails> {
        let (id, playlist) = (parse_id(&id)?, parse_id(&playlist_id)?);
        self.run(self.app.sync_queue_to_playlist(id, playlist))
            .map(Into::into)
    }

    pub fn save_queue_as_playlist(&self, id: String, name: String) -> Result<PlaylistDetails> {
        self.run(self.app.save_queue_as_playlist(parse_id(&id)?, name))
            .map(Into::into)
    }

    pub fn delete_queue(&self, id: String) -> Result<()> {
        self.run(self.app.delete_queue(parse_id(&id)?))
    }
}
