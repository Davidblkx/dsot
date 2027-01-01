use serde::{Deserialize, Serialize};

use super::EntityId;

lossless_enum! {
    /// What comes after the last item of a queue.
    #[derive(Default)]
    LoopMode {
        /// Nothing.
        #[default]
        Off = "off",
        /// The first item.
        Queue = "queue",
        /// Every item is repeated until the user goes on.
        Track = "track",
    }
}

/// What a device plays, or played. Queues are kept, and any device can go on
/// with one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Queue {
    pub id: EntityId,
    pub name: Option<String>,
    /// Endpoint id of the device that started it.
    pub device_id: String,
    /// What that device was called then.
    pub device_name: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    /// Whether a device is using it. Stays set if that one is switched off.
    pub live: bool,
    /// The item that is played. It may be gone by now.
    pub active_item_id: Option<EntityId>,
    pub loop_mode: LoopMode,
    /// Where the recordings are from. The playlist may have changed since.
    pub source_playlist_id: Option<EntityId>,
    #[serde(default)]
    pub deleted: bool,
}

/// The same recording can be in a queue several times.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QueueItem {
    pub id: EntityId,
    pub queue_id: EntityId,
    pub recording_id: EntityId,
    /// Items are sorted by this, see [`positions_between`](super::positions_between).
    pub position: f64,
    pub added_at_ms: i64,
    #[serde(default)]
    pub deleted: bool,
}

impl QueueItem {
    pub fn new(queue_id: EntityId, recording_id: EntityId, position: f64, now_ms: i64) -> Self {
        Self {
            id: EntityId::new(),
            queue_id,
            recording_id,
            position,
            added_at_ms: now_ms,
            deleted: false,
        }
    }
}
