# Task 002: Core Playlists, Persistent Queues, Auto-Pruning & Fast P2P Queue Sync (`crates/core`)

- **Index:** [work/tasks/m17/index.md](./index.md)
- **Parent Plan:** [Plan 017](../../plans/017-milestone-17-queues-and-playlists.md)
- **ADR:** [ADR 010: First-Party Persistent Queues, Playlists, and Fast Queue Sync](../../../docs/adr/010-queues-and-playlists.md)
- **Depends On:** [Task 001](./001-schema-config-and-crdt-sync.md)

## Scope

### In Scope
1. **Playlist service & `App` API (`crates/core/src/storage/playlists.rs` *(new)*, `crates/core/src/app/playlists.rs` *(new)*):**
   - `PlaylistSummary` (`#[serde(flatten)] playlist`, `track_count`, `total_duration_ms`).
   - `PlaylistItemDetails` (`id`, `recording_id`, `position`, `added_at_ms`, `title`, `artist`, `release_id`, `release_title`, `duration_ms`, `playable_asset_id`).
   - `PlaylistDetails` (`#[serde(flatten)] playlist`, `items: Vec<PlaylistItemDetails>`).
   - `App` methods: `list_playlists`, `playlist(id)`, `create_playlist(PlaylistInput)`, `update_playlist(id, PlaylistPatch)`, `delete_playlist(id)`, `duplicate_playlist(id, name?)`, `add_to_playlist(id, recording_ids)`, `add_release_to_playlist(id, release_id)`, `remove_playlist_item(playlist_id, item_id)`, `reorder_playlist_item(playlist_id, item_id, new_index)`.
   - Include `pub playlists: Vec<Playlist>` in `SearchResults` (`LibraryService::search`).
2. **Persistent Queue service & `App` API (`crates/core/src/storage/queues.rs` *(new)*, `crates/core/src/app/queues.rs` *(new)*):**
   - `QueueSummary` (`#[serde(flatten)] queue`, `track_count`, `total_duration_ms`, `is_active_here: bool`, `active_track_title: Option<String>`).
   - `QueueItemDetails` (same track metadata shape as `PlaylistItemDetails`).
   - `QueueDetails` (`#[serde(flatten)] queue`, `is_active_here: bool`, `items: Vec<QueueItemDetails>`).
   - `StartQueueRequest`: source (`recordings: Vec<EntityId>` | `release_id` | `album_id` | `playlist_id`), optional `start_recording_id` / `start_index`, optional `name`.
   - `App` methods:
     - `start_queue(request) -> Result<QueueDetails>`: creates new `Queue` (`live = true`, originating `device_id` & `device_name`, `active_item_id` set to requested start item or first item), marks this device's previous local active queue `live = false`, saves local `active_queue_id` in `meta`, runs auto-pruning, and triggers fast queue sync!
     - `active_queue() -> Result<Option<QueueDetails>>`, `list_queues() -> Result<Vec<QueueSummary>>`, `queue(id) -> Result<QueueDetails>`.
     - `resume_queue(id) -> Result<QueueDetails>`: sets previous local active queue `live = false`, sets `id` `live = true` and local `active_queue_id = Some(id)`, ensures `active_item_id` points to a valid non-deleted item (falls back to first item), triggers fast sync.
     - `enqueue_next(recording_ids)` & `enqueue_end(recording_ids)` (if no active queue exists yet, starts a new queue automatically!).
     - `remove_queue_item(queue_id, item_id)` (if removing `active_item_id`, advances `active_item_id` to next item or previous/None cleanly).
     - `reorder_queue_item(queue_id, item_id, new_index)`.
     - `shuffle_queue(queue_id)` — **destructive shuffle**: keeps items up to and including `active_item_id` in place (`#1..#k`), randomly shuffles upcoming items `#k+1..#N`, writes new `position`s in one transaction!
     - `set_queue_loop(queue_id, LoopMode)`, `set_active_queue_item(queue_id, item_id)`.
     - `next_queue_item(queue_id) -> Result<Option<QueueItemDetails>>` & `previous_queue_item(queue_id) -> Result<Option<QueueItemDetails>>` (respecting `LoopMode::Off`, `LoopMode::Queue`, and `LoopMode::Track`; updates `active_item_id` in SQLite and triggers fast sync!).
     - `sync_queue_to_playlist(queue_id, playlist_id) -> Result<QueueDetails>`: rebuilds the queue's items to match the playlist while **keeping the currently playing recording's `QueueItem` intact and active** (if that recording appears in the playlist, keeps its item ID at that slot and populates items before/after it; if not, keeps it as the active item followed by the playlist items).
     - `save_queue_as_playlist(queue_id, name) -> Result<PlaylistDetails>`.
     - `delete_queue(queue_id)` (clears local `active_queue_id` if deleting the active queue).
3. **Configurable Auto-Pruning:**
   - Executed when `start_queue` creates a new queue using `config.playback`:
     1. Soft-delete non-live queues (never `live = true`, never this device's `active_queue_id`) where **both** `total_duration_ms < min_duration_secs * 1000` **AND** `track_count <= min_tracks` (only when both thresholds > 0).
     2. If remaining non-deleted queues exceed `queue_max_saved` (> 0), soft-delete oldest non-live queues by `updated_at_ms` until within cap.
4. **Fast P2P Queue Sync (`crates/core/src/app/auto_sync.rs`):**
   - Add a fast-debounce (~500 ms) sync trigger (`notify_queue_change`) in `AutoSync` (active whenever networking is started and `auto_sync_debounce_secs > 0` or peers exist) so queue edits push quickly to paired devices (e.g. phone → Raspberry Pi).

### Non-Goals
- CLI, HTTP, Desktop, FFI, or UI wiring (Tasks 003–006).

## Acceptance Criteria & Edge Cases
- Unit & integration tests cover:
  - Playlist CRUD, duplicate, reorder, add release, FTS search; editing a playlist does NOT change a queue started from it.
  - Queue start, enqueue next/end, reorder, remove active item, loop modes (`off`, `queue`, `track`), `next`/`previous`, destructive shuffle keeping `#1..#active` untouched, `sync_queue_to_playlist` (both when active recording is in playlist and when not), `save_queue_as_playlist`.
  - Auto-pruning: keeps 4-track 45-min album, keeps 10-track 20-min album, prunes 2-track 8-min non-live queue, never prunes live queues, enforces `queue_max_saved` oldest-first.
  - **2-node Iroh test:** Device A starts a queue, Device B syncs and resumes it, Device B adds a track to it, and fast sync delivers the new track to Device A automatically!

## Verification Commands
```bash
cargo fmt --all --check
cargo clippy -p dsot-core --all-targets -- -D warnings
cargo test -p dsot-core
```
