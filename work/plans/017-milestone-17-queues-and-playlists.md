# Plan 017: Milestone 17 — Persistent Queues, Playlists, Auto-Advance Playback & Fast Queue Sync

- **Status:** Approved
- **Tasks:** [work/tasks/m17/index.md](../tasks/m17/index.md)
- **ADRs:**
  - [ADR 010: First-Party Persistent Queues, Playlists, and Fast Queue Sync](../../docs/adr/010-queues-and-playlists.md)
  - [ADR 008: Audio Playback Architecture](../../docs/adr/008-audio-playback.md)
  - [ADR 001: Sync and Schema Evolution](../../docs/adr/001-sync-and-schema-evolution.md)
- **Notes:**
  - [work/thoughts/queues_and_playlists.md](../thoughts/queues_and_playlists.md) *(delete once implemented)*

## Goal

Turn **Queues** into a first-party, persistent, CRDT-synced system with **Playlists**, full **auto-advance / Next / Previous / Loop** playback, **destructive Shuffle**, **Sync to Playlist / Save as Playlist**, **Queue History & Cross-Device Resume**, configurable **auto-pruning**, and **fast P2P queue sync** across **Core, CLI, HTTP API, Desktop, Web, and Android (including Android Auto)**.

### Definition of Done

1. **Additive CRDT-Safe Schema (`007_queues_and_playlists.sql`, `schema_epoch = 1`):**
   - Synced tables: `playlists` (+ `playlists_fts`), `playlist_items`, `queues`, `queue_items`.
   - Device-local `active_queue_id` stored in `meta` (never synced).
   - `[playback]` config section (`queue_prune_min_duration_secs = 1800`, `queue_prune_min_tracks = 4`, `queue_max_saved = 50`) with `ConfigEditor` & Settings UI support.
2. **Playlists (`crates/core`):**
   - Create, rename/edit description, duplicate, delete, add recordings (or whole album/release), reorder items, remove items, and include playlists in FTS5 `search`.
3. **First-Party Persistent Queues (`crates/core`):**
   - Starting playback of a track, album/edition, or playlist creates a new `Queue` (`live = true`, `device_id`, `device_name`, `created_at_ms`, `active_item_id`), marks this device's previous live queue `live = false`, sets device-local `active_queue_id`, and runs configurable auto-pruning on old non-live queues.
   - Queue mutations: **Play next** (insert after `active_item_id`), **Add to queue** (append), **Reorder**, **Remove item**, **Set loop mode** (`off | queue | track`), **Destructive Shuffle** (keeps `#1..#active` in place, shuffles upcoming items `#active+1..#N`), **Advance / Previous** (respecting loop mode), **Resume** any saved queue (including from another device — adopts that queue as local `active_queue_id` and starts from beginning of `active_item_id`), **Delete** saved queue, **Sync queue to playlist** (rebuilds queue from playlist while keeping currently playing recording active), and **Save queue as playlist**.
4. **Fast Queue Sync & Live Reload (`crates/core`):**
   - Queue mutations trigger a fast-debounce (~500 ms) P2P sync via `AutoSync` so changes push to paired devices almost immediately.
   - `NodeEvent::SyncCompleted` lets active players live-reload upcoming items of their active queue without interrupting the current track.
5. **Auto-Advance, Next / Previous & Loop Playback (`apps/desktop`, `apps/web`, `apps/android`, `apps/cli`):**
   - When a track ends, the player advances to the next item in the active queue (or loops to start if `loop_mode == queue`, or replays if `loop_mode == track`, or stops at the end if `loop_mode == off`).
   - **PlayerBar** upgraded with **Previous**, **Next**, **Loop** toggle, and **Queue** drawer/link across Web, Desktop, and Android.
   - **Play**, **Play next**, and **Add to queue** actions on Albums/Editions, Tracks, Recordings, and Playlists.
   - Dedicated **Queues** (Active Queue + Saved Queues History with Resume/Shuffle/Sync-to-Playlist/Save-as-Playlist) and **Playlists** views across Web, Desktop, and Android (plus Android Auto Playlists & Queue browsing/playback!).
6. **Docs & Cleanup:** Link ADR 010 in `docs/adr/README.md`, update `docs/guide/playback.md` + `docs/reference/{cli,configuration,http-api}.md`, and delete `work/thoughts/queues_and_playlists.md`.

### Explicit Non-Goals

- Auto-DJ / infinite radio / algorithmic recommendations.
- Real-time collaborative *playlist* editing (playlists are static snapshots; queues are the collaborative live entity).
- Mid-track position resume across devices (resuming starts from the beginning of `active_item_id`).
- Progressive audio streaming (Milestone 18).
- Gapless cross-fade / pre-buffering between tracks (can be layered on the engine later).

---

## Phase 1: Schema (`007_queues_and_playlists.sql`), Config (`[playback]`) & CRDT Sync (`crates/core`)

**Modules:**
- `crates/core/src/storage/sql/007_queues_and_playlists.sql` *(new)* + `migrations.rs` + `projector.rs`
- `crates/core/src/model/{playlist,queue,mod}.rs` *(new)*
- `crates/core/src/config/playback.rs` *(new)* + `config/{mod,template,edit/}.rs`
- `crates/core/src/storage/entities/` (register `Playlist`, `PlaylistItem`, `Queue`, `QueueItem`)

- Fractional `position: f64` ordering helper (`midpoint` + automatic re-spacing when two adjacent positions get within `1e-9` so reorder/insert never runs out of precision and normally touches 1 CRDT cell!).
- `[playback]` config:
  - `queue_prune_min_duration_secs: u64` (default `1800`, env `DSOT_PLAYBACK_QUEUE_PRUNE_MIN_DURATION_SECS`)
  - `queue_prune_min_tracks: usize` (default `4`, env `DSOT_PLAYBACK_QUEUE_PRUNE_MIN_TRACKS`)
  - `queue_max_saved: usize` (default `50`, env `DSOT_PLAYBACK_QUEUE_MAX_SAVED`)
- CRDT sync tests in `sync_integration.rs` proving playlists, queues, item reorders, and destructive shuffles converge cleanly across 2 nodes (`schema_epoch = 1`).

---

## Phase 2: Core Playlist & Queue Engine + Fast Queue Sync (`crates/core`)

**Modules:**
- `crates/core/src/storage/{playlists,queues}.rs` *(new)*
- `crates/core/src/app/{playlists,queues,auto_sync}.rs`

### 2.1 Playlists
- `PlaylistSummary` (`#[serde(flatten)] playlist`, `track_count`, `total_duration_ms`).
- `PlaylistDetails` (`#[serde(flatten)] playlist`, `items: Vec<PlaylistItemDetails>` with recording title, artist, album/release, duration, `playable_asset_id`).
- `App::list_playlists`, `playlist(id)`, `create_playlist`, `update_playlist`, `delete_playlist`, `duplicate_playlist(id, new_name?)`, `add_to_playlist(id, recording_ids)`, `add_release_to_playlist(id, release_id)`, `remove_playlist_item(playlist_id, item_id)`, `reorder_playlist_item(playlist_id, item_id, new_index)`.
- Include `playlists: Vec<Playlist>` in `SearchResults`.

### 2.2 Persistent Queues
- `QueueSummary` (`#[serde(flatten)] queue`, `track_count`, `total_duration_ms`, `is_active_here: bool`, `active_track_title: Option<String>`).
- `QueueDetails` (`#[serde(flatten)] queue`, `is_active_here: bool`, `items: Vec<QueueItemDetails>`).
- Core operations on `App`:
  - `start_queue(StartQueueRequest)` — creates a new `Queue` from recordings / release / album / playlist, sets `live = true`, sets previous local active queue `live = false`, stores local `active_queue_id`, runs auto-pruning, and triggers fast sync!
  - `active_queue() -> Option<QueueDetails>`, `list_queues() -> Vec<QueueSummary>`, `queue(id) -> QueueDetails`.
  - `resume_queue(id) -> QueueDetails` — adopts `id` as local `active_queue_id` (sets `live = true`, previous local queue `live = false`), ensures `active_item_id` points to a valid item (first item if missing), triggers fast sync.
  - `enqueue_next(recording_ids)` & `enqueue_end(recording_ids)` (if no active queue exists yet, starts a new queue automatically!).
  - `remove_queue_item(queue_id, item_id)`, `reorder_queue_item(queue_id, item_id, new_index)`.
  - `shuffle_queue(queue_id)` — destructive shuffle of items strictly after `active_item_id` (or all items if none active), persisted in one transaction.
  - `set_queue_loop(queue_id, LoopMode)`, `set_active_queue_item(queue_id, item_id)`.
  - `next_queue_item(queue_id)` & `previous_queue_item(queue_id)` (respecting `LoopMode::Off | Queue | Track`).
  - `sync_queue_to_playlist(queue_id, playlist_id)` — replaces queue items with playlist's recordings while keeping the active item's recording playing (if the active recording is in the playlist, keeps its item ID at that position; if not, keeps it as the current item followed by the playlist so playback never breaks!).
  - `save_queue_as_playlist(queue_id, name)` — creates a new `Playlist` from the queue's recordings.
  - `delete_queue(queue_id)` — soft-deletes a saved queue (clearing local `active_queue_id` if it was active).
- **Auto-pruning** on `start_queue`:
  - Soft-delete non-live queues (and never the active queue) where `total_duration_ms < min_duration_ms && track_count <= min_tracks` (when both > 0).
  - If non-deleted queues exceed `queue_max_saved` (> 0), soft-delete oldest non-live queues by `updated_at_ms`.
- **Fast Queue Sync (`app/auto_sync.rs`):**
  - Add a `fast_sync` trigger (`~500 ms` debounce) fired by queue mutations so changes propagate to paired peers (e.g. phone → Raspberry Pi) almost immediately without waiting for `auto_sync_debounce_secs`.

---

## Phase 3: CLI, HTTP API, Desktop Auto-Advance Playback & UniFFI

**Modules:**
- `apps/cli/src/commands/{playlist,queue,play}.rs`, `apps/cli/src/http/{playlists,queues}.rs`
- `apps/desktop/src-tauri/src/{playback,commands/}.rs`
- `crates/ffi/src/{playlists,queues}.rs`

- **CLI:**
  - `dsot playlist list|create|show|add|duplicate|delete`
  - `dsot queue list|show|resume|shuffle|sync-to-playlist|save-as-playlist|delete`
  - `dsot play <ID>` also accepts a `--queue <QUEUE_ID>` or `--playlist <PLAYLIST_ID>` or `--release <RELEASE_ID>` to play through all tracks in order!
- **HTTP API** (all behind `require_login`, covered in `apps/cli/src/http/tests/auth.rs`):
  - `/api/v1/playlists`, `/api/v1/playlists/{id}`, `/api/v1/playlists/{id}/duplicate`, `/api/v1/playlists/{id}/items`, `/api/v1/playlists/{id}/items/{item_id}`, `/api/v1/playlists/{id}/reorder`
  - `/api/v1/queues`, `/api/v1/queues/active`, `/api/v1/queues/start`, `/api/v1/queues/enqueue`, `/api/v1/queues/{id}`, `/api/v1/queues/{id}/resume`, `/api/v1/queues/{id}/shuffle`, `/api/v1/queues/{id}/loop`, `/api/v1/queues/{id}/sync-playlist`, `/api/v1/queues/{id}/save-playlist`, `/api/v1/queues/{id}/active-item`, `/api/v1/queues/{id}/next`, `/api/v1/queues/{id}/previous`, `/api/v1/queues/{id}/items/{item_id}`, `/api/v1/queues/{id}/reorder`
- **Desktop (`apps/desktop/src-tauri`):**
  - Upgrade `DesktopPlayback` to watch for track completion (`PlaybackStatus::Stopped` at natural end) and auto-advance via `App::next_queue_item`, plus subscribe to `NodeEvent::SyncCompleted` to live-reload upcoming queue changes from remote devices!
  - Register all playlist, queue, and `playback_next` / `playback_previous` / `playback_play_queue` commands.
- **UniFFI (`crates/ffi`):** Full playlist & queue records + `DsotApp` methods (keeping `crates/ffi` free of desktop audio deps).

---

## Phase 4: Web & Desktop UI + Docs (`apps/web`, `docs/`)

**Modules:** `apps/web/src/routes/{PlaylistsView,PlaylistDetailView,QueuesView}.svelte`, `apps/web/src/components/{PlayerBar,TrackList,AlbumActions}.svelte`, `apps/web/src/components/settings/Playback.svelte`, `apps/web/src/lib/stores/player.svelte.ts`, `docs/`

- **Navigation:** Add **Playlists** and **Queues** (or Queues drawer/page accessible from PlayerBar + nav) to `AppShell.svelte`.
- **Upgraded `PlayerBar.svelte` & `PlayerStore`:**
  - **Previous**, **Play/Pause**, **Next**, **Stop**, **Loop** (`off` / `queue` / `track`), **Seek**, **Volume/Mute**, and **Queue** button.
  - Web `<audio>` `ended` event auto-advances via `client.nextQueueItem(...)`; Desktop auto-advances natively and syncs snapshot.
  - Live queue refresh when remote sync updates the active queue.
- **Play / Play Next / Add to Queue / Add to Playlist** buttons on Albums/Releases, Tracks, Recordings, and Playlists.
- **Queues View (`QueuesView.svelte`):**
  - Top section: **Active Queue** with drag/move-up/move-down reorder, remove item, click any item to jump, **Shuffle** (destructive), **Loop**, **Sync to playlist** modal, **Save as playlist** modal.
  - Bottom section: **Saved Queues (History)** across all devices (showing originating device name, date, track count, duration, live badge) with **Resume** and **Delete**.
- **Playlists View & Detail:** List/create/rename/duplicate/delete playlists, Play playlist (starts new queue), reorder/remove tracks.
- **Settings → Playback:** Configure `queue_prune_min_duration_secs` (minutes), `queue_prune_min_tracks`, and `queue_max_saved`.
- **Docs & Cleanup:** Link ADR 010 in `docs/adr/README.md`, update `docs/guide/playback.md` and `docs/reference/{cli,configuration,http-api}.md`, and delete `work/thoughts/queues_and_playlists.md`.

---

## Phase 5: Android Queues, Playlists, Auto-Advance & Android Auto (`apps/android`)

**Modules:** `apps/android/app/src/main/java/pt/davidpires/dsot/`

- **Repository & FFI wiring** for all playlist & queue methods (`FakeDsotBackend.kt` updated).
- **Auto-advance & Media3 `ExoPlayer` (`ExoPlayback.kt` + `PlayerController.kt` + `DsotMediaLibraryService.kt`):**
  - When a track ends (`STATE_ENDED`), automatically advance via `repository.nextQueueItem(...)` (supporting `Off`, `Queue`, `Track` loop modes) and wire `COMMAND_SEEK_TO_NEXT` / `COMMAND_SEEK_TO_PREVIOUS` so lockscreen, notification, Bluetooth, and **Android Auto** Next/Previous buttons work natively!
  - Live-reload upcoming queue on `SyncCompleted` / refresh.
- **Android UI:**
  - Upgraded `PlayerBar.kt` with **Previous**, **Play/Pause**, **Next**, **Loop**, **Stop**, and tap-to-open **Queues** sheet/screen.
  - **Playlists** & **Queues** screens (Active Queue with reorder/remove/Shuffle/Sync-to-playlist/Save-as-playlist + Saved Queues History with cross-device **Resume**).
  - **Play**, **Play next**, **Add to queue**, and **Add to playlist** actions on Albums & Tracks.
  - **Settings → Playback** queue pruning controls.
  - **Android Auto (`DsotMediaTree.kt`):** Add **Playlists** and **Queues** folders to the root browse tree so you can resume a queue or play a playlist right from your car!
- Android unit tests + `:app:lintDebug`.

---

## Verification Matrix

1. **Core & Sync Tests:** `cargo test --workspace` proves migration `007_queues_and_playlists.sql`, CRDT sync of playlists/queues/reorders/shuffles (`schema_epoch = 1`), destructive shuffle preserving `#1..#active`, `sync_queue_to_playlist` keeping active recording playing, auto-pruning (`< 30m AND <= 4 tracks` + max 50 cap), and fast-debounce sync pushing queue edits between 2 Iroh nodes.
2. **CLI, HTTP API, Desktop & FFI:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, headless `dsot-cli --no-default-features`, `cargo test --workspace`, `cargo clippy/test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml`.
3. **Web & Android:** `npm --prefix apps/web run check && test && build`, `cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug`.
4. **Docs:** Zero broken relative Markdown links across `docs/`, and `work/thoughts/queues_and_playlists.md` deleted.

---

## Proposed Task Breakdown (`work/tasks/m17/` — After Plan Approval)

1. `001-schema-config-and-crdt-sync.md` — Migration `007_queues_and_playlists.sql`, `Playlist`/`PlaylistItem`/`Queue`/`QueueItem` models, fractional ordering, `[playback]` pruning config + `ConfigEditor`, and 2-node CRDT sync tests.
2. `002-core-playlists-queues-pruning-and-fast-sync.md` — Playlist CRUD/duplicate/search, Queue lifecycle (start, resume, enqueue next/end, reorder, remove, destructive shuffle, loop, next/prev, sync-to-playlist, save-as-playlist, auto-pruning), and fast-debounce queue sync in `AutoSync` + 2-node Iroh tests.
3. `003-cli-http-desktop-and-ffi-m17.md` — CLI `dsot playlist|queue` + `dsot play --queue/--playlist/--release`, HTTP `/api/v1/playlists*` & `/api/v1/queues*` (behind `require_login`), Desktop auto-advance + live queue reload + Tauri commands, and UniFFI bindings + tests.
4. `004-web-desktop-player-upgrade-and-queues-ui.md` — Upgraded `PlayerStore` & `PlayerBar` (Next/Prev/Loop/auto-advance), **Queues** view (active queue reorder/shuffle/sync-to-playlist/save-as-playlist + cross-device history & Resume), Play/Play next/Add to queue buttons, Settings → Playback pruning controls, and Vitest tests.
5. `005-web-desktop-playlists-ui-and-docs.md` — **Playlists** view & detail (CRUD, duplicate, reorder, Play, Add to playlist), Search playlist hits, Vitest tests, `docs/` updates, and delete `work/thoughts/queues_and_playlists.md`.
6. `006-android-queues-playlists-auto-advance-and-auto.md` — Android Media3 auto-advance + Next/Prev/Loop (lockscreen/headset/Android Auto), upgraded `PlayerBar`, Queues & Playlists screens, Settings → Playback, Android Auto Playlists & Queues browsing, and Android unit tests + lint.
