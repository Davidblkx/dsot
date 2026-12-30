# Plan 012: Milestone 12 — Network-First P2P Sync, Replace-on-Join, Automatic Sync & Dangling File Cleanup

- **Status:** Approved
- **Tasks:** [work/tasks/m12/index.md](../tasks/m12/index.md)
- **References:**
  - [work/bugs/sync.md](../bugs/sync.md) (root bug report this milestone resolves)
  - [ADR 001: Single-SQLite Storage, Cell-Level LWW Sync, and Schema Evolution](../../docs/adr/001-sync-and-schema-evolution.md)
  - [ADR 003: Library-First Hybrid Runtime, Node Modes, and Iroh Relays](../../docs/adr/003-runtime-and-node-topology.md)
  - [ADR 004: Digital Audio Files, Storage Volumes, Health/Priority Resolution, and Pluggable Backends](../../docs/adr/004-digital-files-and-storage-backends.md)

## Goal

Fix the multi-device pairing & sync bugs in `work/bugs/sync.md` and elevate DSOT's sync model from manual peer-by-peer operations to a **seamless, network-first P2P mesh** (still 100% Iroh P2P under the hood):

1. **Safe Replace-on-Join:** Joining a network when a device already has local catalog data prompts with a clear preview and (on explicit confirmation) cleanly wipes the local SQLite catalog to join the network—**never** deleting physical audio files on disk.
2. **Immediate Mesh Propagation & Smart Network Sync:** Newly paired devices propagate immediately to other online peers; **Sync Network** catches up from the freshest reachable peer first and quickly verifies remaining online peers (O(1) Merkle no-op when already converged).
3. **Automatic Sync (On by Default):** Background sync on startup, every **15 minutes** (`900s`), and **debounced** after local catalog writes—configurable under `[network]` in `config.toml` and Settings UI, running only while the app is open on Android, while always keeping manual **Sync Network** available.
4. **Dangling Physical File Cleanup:** A safe, explicit two-step **"Check dangling files"** tool (CLI + Web/Desktop/Android Settings → Storage) that scans **`managed` local volumes only** (never `read_only`) for unreferenced audio files and deletes them only after explicit user confirmation.

### Definition of Done

1. **Replace-on-Join (`crates/core/src/storage/mod.rs`, `network/pairing.rs`, `app/devices.rs`):**
   - `DsotStore::local_data_summary()` reports counts (`artists`, `releases`, `recordings`, `paired_devices`) when `!is_empty()`.
   - `DsotStore::replace_library(new_library_id)` atomically wipes all synced catalog tables (`sync_cells`, `sync_merkle`, domain tables, FTS5 indexes) inside one SQLite transaction, sets `library_id = new_library_id`, resets `last_hlc`, and **never touches any file on disk**.
   - `App::pair(ticket, replace: bool)`:
     - If local device is empty (or already in the same `library_id`), pairs & syncs immediately.
     - If local device has data in another `library_id` and `replace == false`, returns a structured `LibraryNotEmpty` error with counts + actionable hint (*"Pass `--replace` or confirm to replace this device's local catalog; audio files on disk will not be deleted"*).
     - If `replace == true`, verifies the ticket with the host **first** (so a bad/expired ticket NEVER wipes local data!), then atomically replaces the local catalog, registers the host, and syncs!
2. **Immediate Pairing Propagation & Smart Network Sync (`crates/core/src/app/devices.rs`, `network/`):**
   - When a host accepts a new pairing (`NodeEvent::Paired`), after the new device finishes its initial sync (or immediately on `Paired`), the host triggers a background sync to its other online peers so a 3rd device (`X`) learns about `Z` automatically within seconds!
   - `App::sync_network()` (used by UI "Sync Network" and `dsot sync` with no target):
     - Orders peers by `last_seen_ms DESC` (freshest / always-on peer first), syncs with the first reachable peer to catch up quickly, then checks remaining reachable peers (1 round-trip no-op if already converged, or pulls any unique offline edits).
     - Returns a concise `NetworkSyncReport` (total `peers_synced`, `peers_unreachable`, `cells_sent`, `cells_received`, plus per-peer outcomes).
3. **Automatic Sync Engine (`crates/core/src/config/`, `crates/core/src/app/auto_sync.rs`):**
   - New `[network]` settings (all **on by default**, editable via `ConfigEditor` and Settings UI):
     - `network.auto_sync_on_start: bool` (default `true`)
     - `network.auto_sync_interval_secs: u64` (default `900` = 15 min; `0` disables periodic sync)
     - `network.auto_sync_debounce_secs: u64` (default `10`; `0` disables write-triggered sync)
   - Env overrides: `DSOT_NETWORK_AUTO_SYNC_ON_START`, `DSOT_NETWORK_AUTO_SYNC_INTERVAL_SECS`, `DSOT_NETWORK_AUTO_SYNC_DEBOUNCE_SECS`.
   - `App` spawns a lightweight background auto-sync loop whenever `DsotNode` is running:
     - Runs one startup sync (when `auto_sync_on_start` is true and there are paired peers).
     - Runs periodic sync every `auto_sync_interval_secs` (never overlapping with an in-flight sync—serialized via `tokio::sync::Mutex` / `try_lock` or coalesced!).
     - Listens to a `Notify` channel signaled after local catalog mutations, debouncing for `auto_sync_debounce_secs` before triggering a quiet background sync.
   - **Android lifecycle:** Runs only while the Android app is open / `DsotNode` is active (stops cleanly on app close / network stop; no background `WorkManager` wakeups).
   - **Manual sync preserved:** "Sync Network" button in Web/Desktop/Android and `dsot sync [TARGET]` in CLI remain available anytime.
4. **Dangling Physical File Cleanup (`crates/core/src/files/dangling.rs`, `app/storage.rs`):**
   - `App::find_dangling_files(volume: Option<String>) -> Result<DanglingFilesReport>`:
     - Scans **only `managed` local volumes** (explicitly refusing or skipping `read_only` volumes and S3 buckets!).
     - Finds every audio file inside the volume root whose path is NOT referenced by any non-deleted `file_locations` row for this device + volume (skipping DSOT's volume marker file and hidden dot-files).
     - Returns list of `{ volume, relative_path, absolute_path, size_bytes }` + `total_bytes`.
   - `App::delete_dangling_files(targets: Vec<DanglingFileRef>) -> Result<DeleteDanglingReport>`:
     - Re-verifies every path is inside a `managed` local volume, has no `..` traversal, and is *still* unreferenced in SQLite before calling `fs::remove_file` (and pruning newly empty parent album/artist directories inside the volume root).
   - Exposed in CLI (`dsot file dangling` / `dsot file dangling --delete`), HTTP API (`GET /api/v1/storage/dangling`, `POST /api/v1/storage/dangling/delete`), Tauri Desktop, UniFFI (`crates/ffi`), Web/Desktop Settings → Storage, and Android Settings → Storage.
5. **App Version Display (Web, Desktop & Android):**
   - **Web & Desktop (`apps/web/src/components/AppShell.svelte`):** Show the app version (`vX.Y.Z`, from `health()` / package version) cleanly in the left sidebar footer.
   - **Android (`apps/android` `SettingsScreen.kt`):** Show the app version (`vX.Y.Z`, plus `versionCode` / `core_version`) in the Settings screen.
6. **Bug & Docs Closure:**
   - Update `work/bugs/sync.md` status to `Resolved` (referencing Plan 012) and update `docs/guide/sync.md`, `docs/guide/storage.md`, `docs/reference/cli.md`, `docs/reference/configuration.md`, and `docs/reference/http-api.md`.

### Explicit Non-Goals

- Merging two distinct non-empty libraries automatically (wipe-with-confirmation is deterministic and avoids duplicate UUIDv7 entities).
- Android background `WorkManager` / persistent foreground sync service while the app is closed.
- Deleting files from `read_only` volumes or S3 buckets via the dangling-files tool.
- Moving deleted dangling files to OS Trash (permanent delete with explicit confirmation preview).

---

## Phase 1: Safe Replace-on-Join, Mesh Propagation & Smart Network Sync (`crates/core`)

**Modules:** `crates/core/src/storage/mod.rs`, `crates/core/src/network/pairing.rs`, `crates/core/src/app/devices.rs`, `crates/core/src/error.rs`

- **Safe order on `pair(ticket, replace: true)`:**
  1. Connect to host and perform the `/dsot/pair/1` handshake **before** wiping local DB (so an invalid, expired, or offline ticket leaves local data 100% intact!).
  2. Only after host accepts and returns `library_id`: if `replace == true` and `library_id != local.library_id`, call `store.replace_library(library_id)` inside a single SQLite transaction, register the host, and run initial sync.
  3. If `replace == false` and `!store.is_empty()` and `library_id != local.library_id`: check *before* redeeming the one-time ticket so the ticket isn't wasted! Return `DsotError::LibraryNotEmpty { summary }` so the UI can prompt the user to confirm and re-submit with `replace: true` using the **same** ticket!
- **Host-side propagation on `NodeEvent::Paired`:**
  - When `Y` accepts `Z` and `Z` completes its first sync (or after `Paired`), `Y` spawns a background task to sync with its other paired peers (`X`), so `X` learns about `Z` automatically!
- **Smart `sync_network()`:**
  - Sorts `peers` by `last_seen_ms DESC` (freshest reachable peer first), syncs sequentially with the first reachable peer to catch up fast, then verifies remaining peers concurrently (bounded concurrency, e.g. up to 4 at a time), returning `NetworkSyncReport`.
- **Integration test (`crates/core/tests/iroh_sync.rs`):**
  - 3-node test (`X`, `Y`, `Z`): pair `X`–`Y`, pair `Z`–`Y`, assert `X` automatically learns about `Z` without manual sync on `X`!
  - Replace-on-join test: `Z` has local artists + a physical audio file on disk; `pair(ticket, replace: false)` fails with `LibraryNotEmpty` *without* consuming the ticket; `pair(ticket, replace: true)` succeeds using the same ticket, syncs `Y`'s catalog, and leaves `Z`'s physical audio file untouched on disk!

---

## Phase 2: Automatic Sync Engine & `[network]` Config (`crates/core`)

**Modules:** `crates/core/src/config/{mod,extract,template,edit}.rs`, `crates/core/src/app/auto_sync.rs` *(new)*, `crates/core/src/app/mod.rs`

- Add `auto_sync_on_start: bool` (`true`), `auto_sync_interval_secs: u64` (`900`), `auto_sync_debounce_secs: u64` (`10`) to `NetworkConfig` + `DSOT_NETWORK_AUTO_SYNC_*` env overrides + `ConfigEditor` (`NetworkPatch`) + `DEFAULT_CONFIG_TEMPLATE`.
- `AutoSyncTask` inside `App`:
  - Started when `DsotNode` starts; cancelled cleanly on `App::close()` / `stop_network()`.
  - Uses a single `sync_lock: tokio::sync::Mutex<()>` (with `try_lock` for background ticks so a manual sync never deadlocks and overlapping periodic ticks coalesce cleanly).
  - Local write methods on `App` (library CRUD, catalog import, inbox, file scan/import/organize, device unpair) call `app.notify_local_change()` which wakes the debouncer; after `auto_sync_debounce_secs` of quiet, it runs a background `sync_network()`.
  - `patch_config` dynamically updates auto-sync intervals/flags without requiring a restart (or restarts only the lightweight timer task!).
- Unit tests for debounce coalescing, startup sync, periodic tick, and clean shutdown.

---

## Phase 3: Dangling Physical Files Check & Cleanup (`crates/core`)

**Modules:** `crates/core/src/files/dangling.rs` *(new)*, `crates/core/src/app/storage.rs`

- `find_dangling_files(store, endpoint_id, config, volume: Option<&str>)`:
  - Iterates `managed` local volumes (skipping `read_only` volumes and S3; returns clear error if user explicitly requests a `read_only` volume).
  - Walks the volume root, skips `.dsot-volume` marker and hidden files, recognizes audio extensions (matching `scanner`), and collects any file whose canonical/relative path is not in active `file_locations` for `(endpoint_id, volume)`.
- `delete_dangling_files(store, endpoint_id, config, targets)`:
  - Re-checks volume is `managed`, path stays strictly inside volume root, and file is still unreferenced in SQLite before removing the file and any newly empty subdirectories (stopping at the volume root).
- Offline integration tests proving `read_only` volumes are never touched, referenced files are never deleted, dangling files are found and removed cleanly, and empty parent directories are pruned without deleting the volume root.

---

## Phase 4: Transports (CLI, HTTP API, Tauri Desktop, UniFFI) & UIs (Web, Desktop, Android)

**Modules:** `apps/cli/`, `apps/desktop/src-tauri/`, `crates/ffi/`, `apps/web/`, `apps/android/`, `docs/`

- **CLI (`apps/cli`):**
  - `dsot device pair <TICKET> [--replace]` (prints clear confirmation hint if local library is non-empty).
  - `dsot sync [TARGET]` uses smart network sync when `TARGET` is omitted.
  - `dsot file dangling [--volume <NAME>] [--delete]` (dry-run by default; `--delete` removes dangling files).
- **HTTP API (`apps/cli/src/http/`):**
  - `POST /api/v1/devices/pair` accepts `{ "ticket": "...", "replace": bool }` (returns `409 Conflict` with `{ "code": "library_not_empty", "summary": { ... } }` when confirmation is needed).
  - `POST /api/v1/sync` returns `NetworkSyncReport`.
  - `GET /api/v1/storage/dangling` and `POST /api/v1/storage/dangling/delete`.
- **Desktop (`apps/desktop/src-tauri`) & UniFFI (`crates/ffi`):**
  - Mirror `pair_device(ticket, replace)`, `find_dangling_files`, `delete_dangling_files` cleanly through `App`.
- **Web & Desktop UI (`apps/web`) + Android UI (`apps/android`):**
  - **Devices view:** Framed around **"Your DSOT Network"** with primary **Sync Network** button, device list, and **Join Network (Pair)** flow that displays a clear confirmation dialog when `library_not_empty` is returned (*"Replace this device's local catalog? Audio files on disk will not be deleted."*) and retries with `replace: true`.
  - **Settings → Network:** Controls for **Auto-sync on startup** (default on), **Sync interval (minutes)** (default 15, 0 = off), and **Sync after edits (debounce seconds)** (default 10, 0 = off).
  - **Settings → Storage:** **"Check for dangling files"** button listing unreferenced files in managed volumes with sizes and an explicit **"Delete dangling files"** confirmation modal.
  - **App Version:** Shown in the left sidebar footer on Web & Desktop (`AppShell.svelte`), and in the Settings screen on Android (`SettingsScreen.kt`).
- **Docs & Bug Closure:**
  - Mark `work/bugs/sync.md` as `Resolved` and update `docs/guide/{sync,storage}.md` and `docs/reference/{cli,configuration,http-api}.md`.

---

## Verification Matrix

1. **Core 3-Node Mesh & Replace-on-Join Tests:** `cargo test --workspace` proves `X` automatically learns about `Z` when `Z` pairs with `Y`, `replace: false` preserves local data AND does not consume the ticket, `replace: true` replaces catalog while keeping physical files on disk, auto-sync debounces & runs cleanly, and dangling-file cleanup never touches `read_only` volumes or referenced files.
2. **CLI, HTTP API, Desktop & FFI Tests:** `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo clippy/test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml`.
3. **Web & Android Tests:** `npm --prefix apps/web run check && test && build`, `cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug`.

---

## Proposed Task Breakdown (`work/tasks/m12/` — After Plan Approval)

1. `001-replace-on-join-and-network-sync.md` — `local_data_summary`, `replace_library`, safe ticket-preserving `App::pair(ticket, replace)`, host-side propagation on `Paired`, smart `App::sync_network`, and 3-node integration tests.
2. `002-auto-sync-engine-and-config.md` — `[network]` auto-sync settings (`auto_sync_on_start = true`, `auto_sync_interval_secs = 900`, `auto_sync_debounce_secs = 10`), `ConfigEditor` support, `AutoSyncTask` (startup + periodic + debounced local-write trigger), and unit tests.
3. `003-dangling-physical-files-core-and-cli.md` — `crates/core/src/files/dangling.rs`, `App::{find_dangling_files, delete_dangling_files}`, `dsot device pair --replace`, `dsot file dangling [--delete]`, and offline tests.
4. `004-http-desktop-and-ffi-sync-and-dangling.md` — HTTP `/api/v1/{devices/pair, storage/dangling*}`, Tauri Desktop commands, and UniFFI `crates/ffi` bindings + tests.
5. `005-web-and-desktop-network-sync-and-dangling-ui.md` — Network-first Devices UI with replace-on-join confirmation modal, Settings → Network auto-sync controls, Settings → Storage dangling-files check & delete UI, app version in left sidebar, and Vitest tests.
6. `006-android-network-sync-dangling-ui-and-docs.md` — Android Devices replace-on-join dialog + foreground auto-sync lifecycle + Settings auto-sync, dangling-files & app version UI + unit tests, resolve `work/bugs/sync.md`, and update user/reference docs.
