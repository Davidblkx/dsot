//! Playing one item of a queue after the other.

use std::sync::Arc;
use std::time::Duration;

use dsot_core::app::{App, QueueStep};
use dsot_core::model::EntityId;
use dsot_core::playback::PlaybackStatus;
use dsot_core::{DsotError, Result};
use serde::Serialize;

use super::{DesktopPlayback, DesktopSnapshot, Wanted};

/// How often to look whether a track is over.
const WATCH_INTERVAL: Duration = Duration::from_millis(200);
/// Give up after so many tracks in a row that cannot be played.
const MAX_FAILURES: usize = 5;

/// An item of a queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct QueuePosition {
    pub queue_id: EntityId,
    #[serde(rename = "queue_item_id")]
    pub item_id: EntityId,
}

/// How a wish went.
enum Outcome {
    Ended,
    Failed,
    /// The user wants something else by now.
    Replaced,
}

impl DesktopPlayback {
    /// Play an item, and then the ones after it.
    pub async fn play_queue_item(
        self: &Arc<Self>,
        app: &App,
        position: QueuePosition,
    ) -> Result<DesktopSnapshot> {
        let QueuePosition { queue_id, item_id } = position;
        let queue = app.set_active_queue_item(queue_id, item_id).await?;
        let recording = queue.items.iter().find(|item| item.id == item_id);
        let recording = recording.ok_or_else(|| DsotError::NotFound {
            entity: "queue item",
            id: item_id.to_string(),
        })?;
        let wanted = Wanted::Recording(recording.recording_id);
        let wish = self.start(app, wanted, Some(position)).await?;
        if self.playback_of(wish) == Some(PlaybackStatus::Playing) {
            let (player, app) = (self.clone(), app.clone());
            tauri::async_runtime::spawn(async move { player.follow(&app, wish, position).await });
        } else {
            self.update(wish, |next| next.continues = false);
        }
        Ok(self.snapshot())
    }

    /// Skip to the next item, or the previous one. Without one, the music
    /// stops.
    pub async fn skip(self: &Arc<Self>, app: &App, forward: bool) -> Result<DesktopSnapshot> {
        let playing = self.next().position;
        let (queue_id, from) = match playing {
            Some(position) => (position.queue_id, Some(position.item_id)),
            None => match app.active_queue().await? {
                Some(active) => (active.queue.id, None),
                None => return Ok(self.snapshot()),
            },
        };
        let step = QueueStep { from, ended: false };
        let found = if forward {
            app.next_queue_item(queue_id, step).await
        } else {
            app.previous_queue_item(queue_id, step).await
        };
        match found {
            Ok(Some(item)) => {
                let item_id = item.id;
                let position = QueuePosition { queue_id, item_id };
                self.play_queue_item(app, position).await
            }
            Ok(None) | Err(DsotError::NotFound { .. }) => self.stop().await,
            Err(error) => Err(error),
        }
    }

    /// Play what comes after an item, until the queue ends or the user wants
    /// something else.
    pub(super) async fn follow(&self, app: &App, wish: u64, position: QueuePosition) {
        let last = self.follow_until_end(app, wish, position).await;
        self.update(last, |next| next.continues = false);
    }

    /// Returns the last wish.
    async fn follow_until_end(&self, app: &App, mut wish: u64, mut position: QueuePosition) -> u64 {
        let mut failures = 0;
        loop {
            let ended = match self.outcome(wish).await {
                Outcome::Replaced => return wish,
                Outcome::Ended => true,
                Outcome::Failed => false,
            };
            failures = if ended { 0 } else { failures + 1 };
            if failures == MAX_FAILURES {
                return wish;
            }
            let from = Some(position.item_id);
            let step = QueueStep { from, ended };
            let next = match app.next_queue_item(position.queue_id, step).await {
                Ok(Some(next)) => next,
                // The end, or the queue was deleted.
                Ok(None) | Err(DsotError::NotFound { .. }) => return wish,
                Err(error) => {
                    log::warn!("cannot go on with the queue: {error}");
                    return wish;
                }
            };
            if self.playback_of(wish).is_none() {
                return wish;
            }
            position.item_id = next.id;
            let wanted = Wanted::Recording(next.recording_id);
            wish = match self.start(app, wanted, Some(position)).await {
                Ok(wish) => wish,
                Err(error) => {
                    log::warn!("cannot go on with the queue: {error}");
                    return wish;
                }
            };
        }
    }

    async fn outcome(&self, wish: u64) -> Outcome {
        loop {
            match self.playback_of(wish) {
                None => return Outcome::Replaced,
                Some(PlaybackStatus::Error) => return Outcome::Failed,
                Some(PlaybackStatus::Stopped | PlaybackStatus::Idle) => break,
                Some(_) => tokio::time::sleep(WATCH_INTERVAL).await,
            }
        }
        // The speakers still have the last moment.
        tokio::time::sleep(WATCH_INTERVAL).await;
        match self.playback_of(wish) {
            Some(_) => Outcome::Ended,
            None => Outcome::Replaced,
        }
    }

    /// `None` if the user wants something else by now.
    fn playback_of(&self, wish: u64) -> Option<PlaybackStatus> {
        let next = self.next();
        (next.wish == wish).then(|| self.playback(&next).status)
    }
}
