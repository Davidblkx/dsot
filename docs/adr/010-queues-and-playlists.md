# ADR 010: First-Party Persistent Queues, Playlists, and Fast Queue Sync

- **Status:** Accepted
- **Date:** 2027-01-01
- **Deciders:** David Pires

## Context

Milestone 15 delivered single-track playback across Desktop, CLI, Web, and Android/Android Auto, and Milestone 16 refined the album-first library model. Next, DSOT needs **Playlists** and **Queues** — but traditional music players treat queues as ephemeral, volatile memory that disappears on restart, crash, or accidental click, and conflate playlists with active listening sessions.

We want:
1. **Static, simple Playlists** (ordered lists of recordings) that never silently mutate an active queue.
2. **First-party, persistent, CRDT-synced Queues** so listening sessions survive restarts/crashes, appear in a Queue History across all devices, can be resumed on another device, and can be updated collaboratively (e.g. adding tracks from a phone while a Raspberry Pi / PC is playing).
3. **Destructive Shuffle** (an explicit reorder of upcoming queue items, not a sticky player mode) and **explicit "Sync to playlist"** (rebuilding a queue from a playlist while keeping the current track playing).

## Decision

### 1. Additive CRDT-Safe Schema (`007_queues_and_playlists.sql`, `schema_epoch = 1`)

Four new synced tables (all projecting from `sync_cells`, keeping `schema_epoch = 1`):

- **`playlists`:** `id`, `name`, `description`, `created_at_ms`, `updated_at_ms`, `deleted` (+ `playlists_fts` for search).
- **`playlist_items`:** `id`, `playlist_id`, `recording_id`, `position REAL` (fractional ordering so inserts/reorders touch 1 row instead of rewriting every row!), `added_at_ms`, `deleted`.
- **`queues`:** `id`, `name`, `device_id` (originating device endpoint ID), `device_name`, `created_at_ms`, `updated_at_ms`, `live INTEGER` (whether this queue is currently the active listening session of its device), `active_item_id BLOB` (points to the specific `queue_items.id`, so duplicate recordings in one queue are unambiguous), `loop_mode TEXT` (`"off" | "queue" | "track"`), `source_playlist_id BLOB` (optional origin hint), `deleted`.
- **`queue_items`:** `id`, `queue_id`, `recording_id`, `position REAL`, `added_at_ms`, `deleted`.

**Device-local active queue pointer:**
- Each DSOT instance stores its own local `active_queue_id` in the device-local `meta` table (never synced!).
- Starting a new queue on Phone does **not** kill a queue playing on PC/Raspberry Pi.
- Clicking **Resume** on PC's queue from Phone adopts that **same `queue_id`** as Phone's local `active_queue_id` (enabling collaborative editing and cross-device handoff) and starts from the beginning of `active_item_id`.

### 2. Destructive Shuffle & Explicit Playlist Sync

- **Destructive Shuffle:** Keeps items up to and including `active_item_id` in place (`#1..#k`), randomly shuffles all upcoming items (`#k+1..#N`), and writes their new `position` values in a single transaction. `active_item_id` never moves or breaks.
- **Play a Playlist:** Snapshots the playlist's recordings into a **new Queue** (`source_playlist_id = Some(playlist.id)`). Editing the playlist afterward does not alter the queue.
- **Sync Queue to Playlist:** Explicit user action picking a playlist; rebuilds the queue's items to match the playlist while **keeping the currently playing recording's `QueueItem` intact** (and active) so audio never interrupts!
- **Save Queue as Playlist:** Creates a new static `Playlist` from any queue's current recordings.

### 3. Automatic Queue Pruning (Configurable in `[playback]`)

When a **new** queue is created on a device, DSOT prunes old non-live queues (excluding any device's `live = true` queue and this device's `active_queue_id`) using three configurable `[playback]` settings in `config.toml` (live-editable in Settings, with defaults):

- `queue_prune_min_duration_secs = 1800` (30 minutes)
- `queue_prune_min_tracks = 4`
- `queue_max_saved = 50`

Rule:
1. Soft-delete non-live queues that have **both** `total_duration < queue_prune_min_duration_secs` **AND** `track_count <= queue_prune_min_tracks` (so a 4-track 45-minute album or a 12-track 20-minute punk album is kept, while throwaway 1–4 track listens are cleaned up). Setting either threshold to `0` disables short-queue pruning.
2. If more than `queue_max_saved` non-deleted queues remain, soft-delete the oldest non-live queues (by `updated_at_ms`) until `count <= queue_max_saved` (`0` = unlimited).

*(Note: Since Milestone 18, these settings are shared by all devices in the synced `library_settings` table, with `config.toml` as a fallback. See [ADR 002](./002-configuration.md).)*

### 4. Fast Queue Sync & Live Reload Over Existing Iroh Sync

- No new network protocol or central event server is needed.
- Mutations to `queues` / `queue_items` notify `AutoSync` with a **fast debounce** (~500 ms) instead of waiting for `auto_sync_debounce_secs` (10 s). Because cell-level CRDT sync only transfers changed cells, adding a track to a queue syncs in a few hundred bytes (~tens of ms over LAN/Iroh).
- When `DsotNode` emits `NodeEvent::SyncCompleted`, active players (Desktop, Web polling, Android) re-read their `active_queue_id` from SQLite: if upcoming items changed (e.g. a phone added tracks to a Raspberry Pi's active queue), the player seamlessly updates its upcoming queue without interrupting the currently playing track!

## Consequences

- **Positive:** Queues never vanish on crash/restart; cross-device handoff and collaborative queue editing work cleanly over existing P2P CRDT sync; zero confusion between static playlists and live queues; `schema_epoch = 1` preserved.
- **Negative / Trade-offs:** Fractional `position` values need occasional re-indexing if thousands of consecutive insertions happen between the same two items (handled automatically whenever a gap shrinks below an epsilon). Pruning settings are per-device until DSOT adds synced library settings.
