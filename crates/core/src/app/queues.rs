//! Queues: what devices play. Changes reach the other devices at once.

use super::{App, required};
use crate::error::Result;
use crate::model::{EntityId, LoopMode};
use crate::storage::{
    LibraryService, PlaylistDetails, QueueDetails, QueueItemDetails, QueueOwner, QueueStep,
    QueueSummary, StartQueueRequest,
};

impl App {
    /// Like [`Self::library`], and tell the other devices soon.
    async fn queue_change<R: Send + 'static>(
        &self,
        change: impl FnOnce(&mut LibraryService<'_>) -> Result<R> + Send + 'static,
    ) -> Result<R> {
        let result = self.library(change).await?;
        self.0.queue_changes.notify_one();
        Ok(result)
    }

    /// Create a queue that this device uses from now on.
    pub async fn start_queue(&self, request: StartQueueRequest) -> Result<QueueDetails> {
        let config = self.config();
        let owner = QueueOwner {
            device_id: self.0.identity.endpoint_id().to_string(),
            device_name: config.device.name,
        };
        let limits = config.playback;
        self.queue_change(move |library| library.start_queue(request, owner, limits))
            .await
    }

    /// The queue that this device uses.
    pub async fn active_queue(&self) -> Result<Option<QueueDetails>> {
        self.library(|library| library.active_queue()).await
    }

    /// The queues of all devices, the one changed last first.
    pub async fn list_queues(&self) -> Result<Vec<QueueSummary>> {
        self.library(|library| library.list_queue_summaries()).await
    }

    pub async fn queue(&self, id: EntityId) -> Result<QueueDetails> {
        self.library(move |library| library.queue_details(id)).await
    }

    /// Use a queue on this device, also one that another device started. Both
    /// share it then.
    pub async fn resume_queue(&self, id: EntityId) -> Result<QueueDetails> {
        self.queue_change(move |library| library.resume_queue(id))
            .await
    }

    /// Play recordings after the current one.
    pub async fn enqueue_next(&self, recordings: Vec<EntityId>) -> Result<QueueDetails> {
        self.enqueue(recordings, true).await
    }

    /// Play recordings after all others.
    pub async fn enqueue_end(&self, recordings: Vec<EntityId>) -> Result<QueueDetails> {
        self.enqueue(recordings, false).await
    }

    /// Starts a queue if this device has none.
    async fn enqueue(&self, recordings: Vec<EntityId>, next: bool) -> Result<QueueDetails> {
        match self.active_queue().await? {
            Some(active) => {
                let id = active.queue.id;
                self.queue_change(move |library| library.add_to_queue(id, &recordings, next))
                    .await
            }
            None => {
                let request = StartQueueRequest {
                    recordings,
                    ..Default::default()
                };
                self.start_queue(request).await
            }
        }
    }

    pub async fn remove_queue_item(&self, id: EntityId, item: EntityId) -> Result<QueueDetails> {
        self.queue_change(move |library| library.remove_queue_item(id, item))
            .await
    }

    pub async fn reorder_queue_item(
        &self,
        id: EntityId,
        item: EntityId,
        new_index: usize,
    ) -> Result<QueueDetails> {
        self.queue_change(move |library| library.reorder_queue_item(id, item, new_index))
            .await
    }

    /// Put everything after the active item in a random order, for good.
    pub async fn shuffle_queue(&self, id: EntityId) -> Result<QueueDetails> {
        self.queue_change(move |library| library.shuffle_queue(id))
            .await
    }

    pub async fn set_queue_loop(&self, id: EntityId, mode: LoopMode) -> Result<QueueDetails> {
        self.queue_change(move |library| library.set_queue_loop(id, mode))
            .await
    }

    /// Go to an item of the queue.
    pub async fn set_active_queue_item(
        &self,
        id: EntityId,
        item: EntityId,
    ) -> Result<QueueDetails> {
        self.queue_change(move |library| {
            library.set_active_queue_item(id, item)?;
            library.queue_details(id)
        })
        .await
    }

    /// Go to the next item with a file and return it. `None` at the end.
    pub async fn next_queue_item(
        &self,
        id: EntityId,
        step: QueueStep,
    ) -> Result<Option<QueueItemDetails>> {
        self.queue_change(move |library| library.next_queue_item(id, step))
            .await
    }

    /// Go to the previous item with a file and return it. At the start, that is
    /// the first one again.
    pub async fn previous_queue_item(
        &self,
        id: EntityId,
        step: QueueStep,
    ) -> Result<Option<QueueItemDetails>> {
        self.queue_change(move |library| library.previous_queue_item(id, step))
            .await
    }

    /// Replace what is in a queue by a playlist, except for the active item.
    pub async fn sync_queue_to_playlist(
        &self,
        id: EntityId,
        playlist: EntityId,
    ) -> Result<QueueDetails> {
        self.queue_change(move |library| library.sync_queue_to_playlist(id, playlist))
            .await
    }

    pub async fn save_queue_as_playlist(
        &self,
        id: EntityId,
        name: String,
    ) -> Result<PlaylistDetails> {
        let name = required("the name", &name)?;
        self.library(move |library| library.save_queue_as_playlist(id, &name))
            .await
    }

    pub async fn delete_queue(&self, id: EntityId) -> Result<()> {
        self.queue_change(move |library| library.delete_queue(id))
            .await
    }
}
