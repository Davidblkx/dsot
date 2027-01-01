//! `[playback]`: which queues are kept.

use bakunin_config::Value;
use serde::Serialize;

use super::ConfigWarning;
use super::extract::{Extractor, integer};
use super::loader::tree;

/// Old queues are deleted when a new one is started, but never those that a
/// device is using.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PlaybackConfig {
    /// Queues are deleted if they are shorter than this, and also do not have
    /// more than `queue_prune_min_tracks`; 0 to keep them.
    pub queue_prune_min_duration_secs: u64,
    /// See above; 0 to keep short queues.
    pub queue_prune_min_tracks: usize,
    /// The oldest queues are deleted if there are more; 0 for no limit.
    pub queue_max_saved: usize,
}

impl Default for PlaybackConfig {
    fn default() -> Self {
        Self {
            queue_prune_min_duration_secs: 1800,
            queue_prune_min_tracks: 4,
            queue_max_saved: 50,
        }
    }
}

pub(super) fn default_tree(config: &PlaybackConfig) -> Value {
    let number = |number: usize| Value::from(number as u64);
    tree([
        (
            "queue_prune_min_duration_secs",
            Value::from(config.queue_prune_min_duration_secs),
        ),
        (
            "queue_prune_min_tracks",
            number(config.queue_prune_min_tracks),
        ),
        ("queue_max_saved", number(config.queue_max_saved)),
    ])
}

pub(super) fn apply(config: &mut PlaybackConfig, raw: &Value, warnings: &mut Vec<ConfigWarning>) {
    let section = raw.get("playback");
    let mut fields = Extractor::new(&section, "playback.", warnings);
    let duration = &mut config.queue_prune_min_duration_secs;
    fields.set("queue_prune_min_duration_secs", duration, integer);
    let tracks = &mut config.queue_prune_min_tracks;
    fields.set("queue_prune_min_tracks", tracks, integer);
    fields.set("queue_max_saved", &mut config.queue_max_saved, integer);
}
