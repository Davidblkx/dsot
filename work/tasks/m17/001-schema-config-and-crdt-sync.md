# Task 001: Additive Schema (`007_queues_and_playlists.sql`), Models, `[playback]` Config & CRDT Sync (`crates/core`)

- **Index:** [work/tasks/m17/index.md](./index.md)
- **Parent Plan:** [Plan 017](../../plans/017-milestone-17-queues-and-playlists.md)
- **ADR:** [ADR 010: First-Party Persistent Queues, Playlists, and Fast Queue Sync](../../../docs/adr/010-queues-and-playlists.md)
- **Depends On:** None

## Scope

### In Scope
1. **Additive SQLite migration (`crates/core/src/storage/sql/007_queues_and_playlists.sql` *(new)* + `migrations.rs`):**
   - Keep `schema_epoch = 1`!
   - `playlists`: `seq INTEGER PRIMARY KEY`, `id BLOB NOT NULL UNIQUE`, `name TEXT NOT NULL`, `description TEXT`, `created_at_ms INTEGER NOT NULL`, `updated_at_ms INTEGER NOT NULL`, `deleted INTEGER NOT NULL DEFAULT 0` + `playlists_fts` virtual table & insert/update/delete triggers.
   - `playlist_items`: `seq INTEGER PRIMARY KEY`, `id BLOB NOT NULL UNIQUE`, `playlist_id BLOB NOT NULL`, `recording_id BLOB NOT NULL`, `position REAL NOT NULL`, `added_at_ms INTEGER NOT NULL`, `deleted INTEGER NOT NULL DEFAULT 0` + index on `(playlist_id, position)`.
   - `queues`: `seq INTEGER PRIMARY KEY`, `id BLOB NOT NULL UNIQUE`, `name TEXT`, `device_id TEXT NOT NULL`, `device_name TEXT NOT NULL`, `created_at_ms INTEGER NOT NULL`, `updated_at_ms INTEGER NOT NULL`, `live INTEGER NOT NULL DEFAULT 0`, `active_item_id BLOB`, `loop_mode TEXT NOT NULL DEFAULT 'off'`, `source_playlist_id BLOB`, `deleted INTEGER NOT NULL DEFAULT 0` + index on `(updated_at_ms)`.
   - `queue_items`: `seq INTEGER PRIMARY KEY`, `id BLOB NOT NULL UNIQUE`, `queue_id BLOB NOT NULL`, `recording_id BLOB NOT NULL`, `position REAL NOT NULL`, `added_at_ms INTEGER NOT NULL`, `deleted INTEGER NOT NULL DEFAULT 0` + index on `(queue_id, position)`.
2. **Domain models (`crates/core/src/model/{playlist,queue,mod}.rs`):**
   - `Playlist`, `PlaylistItem`, `LoopMode` (`Off`, `Queue`, `Track` via `lossless_enum!`), `Queue`, `QueueItem`.
   - Extend `EntityKind` with `Playlist`, `PlaylistItem`, `Queue`, `QueueItem`.
   - Fractional ordering helper (`position_between(before: Option<f64>, after: Option<f64>) -> Option<f64>` returning `None` when the gap is `< 1e-9` so callers cleanly re-space positions `1000.0, 2000.0, ...` in a single batch!).
3. **CRDT entities & projector (`crates/core/src/storage/entities/`, `projector.rs`):**
   - Implement `LibraryEntity` for `Playlist`, `PlaylistItem`, `Queue`, `QueueItem` and register them in `projector.rs` so incremental sync & `reproject` handle them cleanly.
   - Device-local `active_queue_id` helper reading/writing `meta` (`active_queue_id` key, never written to `sync_cells`).
4. **`[playback]` configuration (`crates/core/src/config/playback.rs` *(new)*, `config/{mod,template,edit/}.rs`):**
   - `PlaybackConfig`:
     - `pub queue_prune_min_duration_secs: u64` (default `1800`, env `DSOT_PLAYBACK_QUEUE_PRUNE_MIN_DURATION_SECS`)
     - `pub queue_prune_min_tracks: usize` (default `4`, env `DSOT_PLAYBACK_QUEUE_PRUNE_MIN_TRACKS`)
     - `pub queue_max_saved: usize` (default `50`, env `DSOT_PLAYBACK_QUEUE_MAX_SAVED`)
   - Wire into `DsotConfig`, `DEFAULT_CONFIG_TEMPLATE`, `ConfigEditor` (`PlaybackPatch` on `ConfigPatch`), and `App::patch_config` (live reload — never requires restart!).

### Non-Goals
- High-level Playlist/Queue service methods, auto-pruning logic, or fast queue sync (Task 002).
- CLI, HTTP, Desktop, FFI, or UI wiring (Tasks 003–006).

## Acceptance Criteria & Edge Cases
- Opening an existing DB migrates cleanly from version 6 to 7 without losing data.
- `sync_integration.rs` proves 2-node CRDT sync for `Playlist`, `PlaylistItem`, `Queue`, `QueueItem`, fractional `position` reorders, and `reproject` (`schema_epoch = 1`).
- `[playback]` config parsing, env overrides, and `ConfigEditor` round-trip tests pass (including `0` values disabling thresholds).

## Verification Commands
```bash
cargo fmt --all --check
cargo clippy -p dsot-core --all-targets -- -D warnings
cargo test -p dsot-core
```
