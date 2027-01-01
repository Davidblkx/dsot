# Task 003: CLI, HTTP API, Desktop Auto-Advance Playback & UniFFI Wiring for M17

- **Index:** [work/tasks/m17/index.md](./index.md)
- **Parent Plan:** [Plan 017](../../plans/017-milestone-17-queues-and-playlists.md)
- **ADR:** [ADR 010: First-Party Persistent Queues, Playlists, and Fast Queue Sync](../../../docs/adr/010-queues-and-playlists.md)
- **Depends On:** [Task 001](./001-schema-config-and-crdt-sync.md), [Task 002](./002-core-playlists-queues-pruning-and-fast-sync.md)

## Scope

### In Scope
1. **CLI (`apps/cli/src/commands/`):**
   - `dsot playlist list|create|show|add|duplicate|delete` (`--json`).
   - `dsot queue list|show|resume|shuffle|sync-to-playlist|save-as-playlist|delete` (`--json`).
   - Extend `dsot play`: allow `--queue <QUEUE_ID>`, `--playlist <PLAYLIST_ID>`, or `--release <RELEASE_ID>` (creating/resuming a queue and auto-advancing through its tracks with clean Ctrl-C stop; headless build keeps its clear no-audio error).
2. **HTTP API (`apps/cli/src/http/`):**
   - All new routes behind `require_login` (add every route to `apps/cli/src/http/tests/auth.rs`!):
     - `GET /api/v1/playlists`, `POST /api/v1/playlists`, `GET /api/v1/playlists/{id}`, `PATCH /api/v1/playlists/{id}`, `DELETE /api/v1/playlists/{id}`, `POST /api/v1/playlists/{id}/duplicate`, `POST /api/v1/playlists/{id}/items`, `DELETE /api/v1/playlists/{id}/items/{item_id}`, `POST /api/v1/playlists/{id}/reorder`
     - `GET /api/v1/queues`, `GET /api/v1/queues/active`, `POST /api/v1/queues/start`, `POST /api/v1/queues/enqueue`, `GET /api/v1/queues/{id}`, `DELETE /api/v1/queues/{id}`, `POST /api/v1/queues/{id}/resume`, `POST /api/v1/queues/{id}/shuffle`, `PUT /api/v1/queues/{id}/loop`, `POST /api/v1/queues/{id}/sync-playlist`, `POST /api/v1/queues/{id}/save-playlist`, `PUT /api/v1/queues/{id}/active-item`, `POST /api/v1/queues/{id}/next`, `POST /api/v1/queues/{id}/previous`, `DELETE /api/v1/queues/{id}/items/{item_id}`, `POST /api/v1/queues/{id}/reorder`
3. **Desktop Auto-Advance & Tauri Commands (`apps/desktop/src-tauri/src/`):**
   - Upgrade `DesktopPlayback` to automatically advance to the next item in the active queue when a track finishes naturally (respecting `LoopMode::Off | Queue | Track`), and add `playback_play_queue_item(queue_id, item_id)`, `playback_next()`, and `playback_previous()` commands.
   - Register all playlist, queue, and playback commands in `lib.rs`.
4. **UniFFI Bindings (`crates/ffi/src/`):**
   - Add `crates/ffi/src/playlists.rs` & `crates/ffi/src/queues.rs` exposing all playlist & queue records and `DsotApp` methods (plus updated `SearchResults` with `playlists`).
   - Keep `crates/ffi` free of desktop audio deps!

### Non-Goals
- Web/Desktop Svelte UI changes (Tasks 004 & 005).
- Android Kotlin UI / Media3 changes (Task 006).

## Acceptance Criteria & Edge Cases
- HTTP auth test verifies `401` on every new playlist and queue endpoint without login.
- CLI, HTTP, Desktop (`apps/desktop/src-tauri/tests/commands.rs`), and FFI (`crates/ffi/tests/`) offline tests cover playlists, queues, destructive shuffle, sync-to-playlist, save-as-playlist, and auto-advance/next/prev.
- `cargo clippy -p dsot-cli --no-default-features --all-targets -- -D warnings` passes cleanly.

## Verification Commands
```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p dsot-cli --no-default-features --all-targets -- -D warnings
cargo test --workspace
cargo clippy --locked --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
```
