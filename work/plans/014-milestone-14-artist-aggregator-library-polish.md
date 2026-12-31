# Plan 014: Milestone 14 — Artist Aggregator, Activity & Task Progress, Library Polish, and ACL-Safe Saves

- **Status:** Approved
- **Tasks:** [work/tasks/m14/index.md](../tasks/m14/index.md)
- **Issues & Notes:**
  - [Issue #1 — Report screen size](https://github.com/Davidblkx/dsot/issues/1)
  - [Issue #2 — Library wide screen](https://github.com/Davidblkx/dsot/issues/2)
  - [Issue #3 — Card view in Library](https://github.com/Davidblkx/dsot/issues/3)
  - [Issue #4 — Artist aggregator](https://github.com/Davidblkx/dsot/issues/4)
  - [work/thoughts/fix_write.md](../thoughts/fix_write.md) — Settings cannot be saved where `chmod` is refused
- **References:**
  - [README.md](../../README.md)
  - [ADR 001: Sync and Schema Evolution](../../docs/adr/001-sync-and-schema-evolution.md)
  - [ADR 006: Multi-Provider Catalog and External IDs](../../docs/adr/006-multi-provider-catalog-and-external-ids.md)

## Goal

Ship a cohesive quality-of-life, observability, and catalog-curation milestone:

1. **ACL-safe file writes ([fix_write.md](../thoughts/fix_write.md)):** Treat `set_permissions` failures caused by `ErrorKind::PermissionDenied` or `ErrorKind::Unsupported` as best-effort in both `config/edit.rs` (`replace_file`) and `files/tags.rs` (`write_verified`) so saving settings, remapping storage, and writing tags work on `aclmode=restricted` ZFS datasets (e.g. TrueNAS) and SMB/FUSE mounts.
2. **Modal height fix ([#1](https://github.com/Davidblkx/dsot/issues/1)):** Fix `<dialog>` in `apps/web/src/components/Modal.svelte` stretching to full viewport height on WebKitGTK/Desktop so modals size tightly to their content.
3. **Wide-screen layout ([#2](https://github.com/Davidblkx/dsot/issues/2)):** Center main content on wide viewports (`margin-inline: auto`), keeping forms/settings at a comfortable reading width (`1120px`) while allowing the Library view to expand wider on large screens.
4. **Library Card/Grid View ([#3](https://github.com/Davidblkx/dsot/issues/3)):** Add a toggleable wrapping card grid view (showing artist **name** and **release count**) alongside the existing list view across **Web, Desktop, and Android**, persisting the user's preferred mode locally.
5. **Artist Aggregator — Merge & Enrich ([#4](https://github.com/Davidblkx/dsot/issues/4)):**
   - **Automatic duplicate suggestions** (normalized name matching so e.g. `AC/DC` & `ACDC` or `The Beatles` & `Beatles` surface automatically) **plus manual multi-select** of any artists.
   - **CRDT-safe merge:** Re-point `release_groups`, `recordings`, `artist_aliases`, and `external_ids` (`entity_kind = 'artist'`) to the chosen primary artist, add each merged artist's name as an `ArtistAlias` on the primary artist (deduplicated case-insensitively), fill missing primary fields (`mbid`, `sort_name`, `disambiguation`) from merged artists when empty, and soft-delete the duplicate artists (`deleted = true`). Audio files on disk are left untouched.
   - **Catalog artist enrichment:** Search configured catalogs (**Deezer**, **MusicBrainz**, **Discogs**) for an artist, fetch artist metadata (`mbid`, `sort_name`, `disambiguation`, `external_id`, `aliases`), preview changes, and apply with empty fields checked by default and optional checkboxes to overwrite existing fields.
   - Available across **Core, CLI, HTTP API, Desktop (Tauri), Web, UniFFI, and Android**.
6. **Live Activity / Tasks Progress & Cancellation:**
   - In-memory `TaskRegistry` inside `App` (zero SQLite migrations) tracking active and recently finished long-running operations: **Sync**, **Storage Scan**, **Storage Mirror**, **Import**, and **Organize**.
   - Reports real-time progress (`completed`, `total`, `unit`, `detail`, `bytes_transferred`, `started_at_ms`, `finished_at_ms`, `status`, `cancellable`, `error`).
   - Supports **cancelling** running tasks cleanly (checked between files/batches/sync rounds) and **clearing finished** history.
   - Accessible from a **header button with a live running-count badge** opening a drawer/modal/sheet on **Web, Desktop, and Android** (keeping navigation bars uncluttered).
7. **Android Update Check:**
   - Add an **Updates** section in Android **Settings** (alongside the app version) that checks `https://github.com/Davidblkx/dsot/releases/latest/download/latest.json` (static CDN, no GitHub API rate limits), compares SemVer against `BuildConfig.VERSION_NAME`, shows release notes when a newer version is available, and provides an **"Open GitHub release"** button (`https://github.com/Davidblkx/dsot/releases/tag/v<version>`).

### Explicit Non-Goals

- Automatically reorganizing or re-tagging audio files on disk during an artist merge (users can run Organize / Write Tags afterward when ready).
- Persisting task history across restarts (tasks are ephemeral runtime state in memory).
- Splitting a previously merged artist back apart (undo/unmerge).
- Album/release-group merging (Milestone 14 focuses on artists).
- SQLite schema migrations (`schema_epoch` stays `1`).

---

## Phase 1: ACL-Safe File Writes (`crates/core`)

**Modules:** `crates/core/src/config/edit.rs`, `crates/core/src/config/edit/tests.rs`, `crates/core/src/files/tags.rs`

- Add a small helper `allow_permission_refusal(path, result: io::Result<()>) -> io::Result<()>` that logs at `debug` and returns `Ok(())` when `error.kind()` is `ErrorKind::PermissionDenied | ErrorKind::Unsupported`, and propagates every other error.
- Use it in:
  - `crates/core/src/config/edit.rs` (`replace_file`): temp file is created with mode `0600` on Unix (or inherits folder ACLs on ACL-restricted filesystems).
  - `crates/core/src/files/tags.rs` (`write_verified`): `Staged::copy` uses `fs::File::create_new` (default umask / inherited ACLs, never `0600`), so skipping `set_permissions` keeps music files readable by other apps.
- Unit tests verifying `PermissionDenied` and `Unsupported` are tolerated while other errors still fail.
- Remove `work/thoughts/fix_write.md` once implemented and verified.

---

## Phase 2: Core Artist Aggregator, Release Counts & Catalog Artist Search (`crates/core`)

**Modules:**
- `crates/core/src/storage/artists.rs` *(new)*, `crates/core/src/storage/mod.rs`
- `crates/core/src/catalog/mod.rs`, `crates/core/src/catalog/{chain,deezer,discogs,musicbrainz}.rs`
- `crates/core/src/app/artists.rs` *(new)*, `crates/core/src/app/mod.rs`

### 2.1 Artist Summaries with Release Count
- Add `ArtistSummary { #[serde(flatten)] pub artist: Artist, pub release_count: usize }` backed by a single SQL query (`LEFT JOIN release_groups ... LEFT JOIN releases ... WHERE deleted = 0 GROUP BY a.id`) so listing 1,000+ artists is a single fast query with zero N+1 lookups and 100% backward-compatible JSON.

### 2.2 Suggested Duplicate Artists
- Add `DuplicateArtistGroup { key: String, artists: Vec<ArtistSummary> }` and `LibraryService::duplicate_artist_groups()`.
- Normalization key (`normalize_artist_name`):
  1. Unicode lowercase + strip diacritics/accents (reusing `catalog::text` normalization helpers).
  2. Replace standalone `&` with `and`.
  3. Strip leading `"the "` (when followed by another word).
  4. Strip all non-alphanumeric characters (punctuation, slashes, spaces) so `AC/DC` matches `ACDC`, `The Beatles` matches `Beatles`, and `Simon & Garfunkel` matches `Simon and Garfunkel`.
- Group non-deleted artists sharing a non-empty normalized key (`len >= 2`), plus artists sharing a non-null `mbid` or an existing `ArtistAlias` matching another artist's normalized name. Sort deterministically.

### 2.3 CRDT-Safe Artist Merge
- Add `MergeArtistsRequest { target_id: EntityId, source_ids: Vec<EntityId> }` and `MergeArtistsReport` (`target`, `merged_count`, `aliases_added`, `release_groups_moved`, `recordings_moved`, `external_ids_moved`).
- Validation: `target_id` exists and is not deleted; `source_ids` non-empty, deduplicated, excludes `target_id`, every source exists and is not deleted.
- Transactional execution inside `LibraryService::merge_artists`:
  1. For each source artist:
     - Add `source.name` as an `ArtistAlias` on `target_id` (case-insensitively deduplicated against `target.name` and existing aliases); move or deduplicate source's aliases.
     - Re-point non-deleted `ReleaseGroup`s and `Recording`s to `target_id` via `self.put(...)` (emitting CRDT cells).
     - Copy non-deleted `ExternalId`s (`EntityKind::Artist`) to `target_id` and soft-delete old rows.
     - Fill empty `mbid`, `sort_name`, and `disambiguation` on `target` from sources (first non-empty wins).
     - Soft-delete source artist via `self.delete::<Artist>(source.id)?`.
  2. Persist updated `target` via `self.put(&target)?`.

### 2.4 Catalog Artist Search, Lookup & Enrichment
- Extend `CatalogProvider` across **MusicBrainz**, **Deezer**, and **Discogs**:
  - `search_artists(query: &str, limit: u32) -> Result<Vec<CatalogArtistSummary>>` (`provider`, `external_id`, `mbid`, `name`, `sort_name`, `disambiguation`).
  - `lookup_artist(external_id: &str) -> Result<CatalogArtistDetails>` (`provider`, `external_id`, `mbid`, `name`, `sort_name`, `disambiguation`, `aliases: Vec<String>`).
    - **MusicBrainz:** `GET /ws/2/artist?query=...` and `GET /ws/2/artist/{mbid}?inc=aliases` (through existing rate-limited `music_brainz` client).
    - **Deezer:** `GET /search/artist?q=...` and `GET /artist/{id}`.
    - **Discogs:** `GET /database/search?type=artist&q=...` and `GET /artists/{id}` (`namevariations` → `aliases`).
- Expose on `ProviderChain` and `App`:
  - `App::search_catalog_artists(query, provider?, limit?) -> CatalogArtistSearchReport`
  - `App::lookup_catalog_artist(provider, external_id) -> CatalogArtistDetails`
  - `App::enrich_artist(EnrichArtistRequest) -> EnrichArtistReport` (explicit optional fields for `name`, `sort_name`, `disambiguation`, `mbid`, `add_aliases`, `external_id: Option<(provider, id)>` so every UI previews and submits exact chosen fields).

---

## Phase 3: Core Activity / Task Progress Registry & Cancellation (`crates/core`)

**Modules:**
- `crates/core/src/app/tasks.rs` *(new)*, `crates/core/src/app/mod.rs`
- `crates/core/src/files/scanner.rs`, `crates/core/src/files/mirror.rs`, `crates/core/src/files/importer.rs`, `crates/core/src/files/organize.rs`
- `crates/core/src/network/mod.rs`, `crates/core/src/network/sync_transport.rs`, `crates/core/src/sync/session.rs`

### 3.1 `TaskRegistry` & `TaskInfo`
- In-memory registry inside `App` (`Arc<Mutex<TaskRegistry>>`), bounded history (keeps all active tasks + up to 20 most recent finished tasks):
  ```rust
  pub enum TaskKind { Sync, Scan, Mirror, Import, Organize }
  pub enum TaskStatus { Running, Completed, Failed, Cancelled }

  pub struct TaskInfo {
      pub id: u64,
      pub kind: TaskKind,
      pub title: String,
      pub status: TaskStatus,
      pub completed: u64,
      pub total: Option<u64>,
      pub unit: String,                 // e.g. "files", "peers", "cells"
      pub detail: Option<String>,       // e.g. "default — 01-Track.flac" or "nas (1,240 cells)"
      pub bytes_transferred: Option<u64>,
      pub cancellable: bool,
      pub started_at_ms: i64,
      pub finished_at_ms: Option<i64>,
      pub error: Option<String>,
  }
  ```
- Each task gets a lightweight `TaskHandle` (wraps `id`, `Arc<AtomicBool>` cancel flag, and `TaskRegistry` ref) with `.set_total()`, `.advance()`, `.set_detail()`, `.add_bytes()`, `.is_cancelled()`, and RAII drop guard so tasks never get stuck in `Running` if an error or early return occurs.
- `App` methods:
  - `App::tasks() -> Vec<TaskInfo>` (active first, then recent finished newest-first)
  - `App::cancel_task(id: u64) -> Result<bool>` (sets cancel flag; for `Mirror` also signals `mirror.stop`)
  - `App::clear_finished_tasks() -> usize`

### 3.2 Wiring Long-Running Operations
1. **Storage Scan (`scanner.rs` + `app/storage.rs`):**
   - Quick candidate-file discovery pass per volume to populate `total` (so 28,000 files immediately show `0 / 28,000 files`), then update `completed` & `detail` (volume name + added/updated counts, throttled to every ~100ms or ~25 files so overhead is negligible).
   - Check `cancel` flag between files; if cancelled, stop scanning cleanly and return partial results (or mark task `Cancelled`).
2. **Sync (`sync/session.rs` + `network/mod.rs` + `app/devices.rs` + `app/auto_sync.rs`):**
   - Register a `Sync` task for both manual (`sync_network`, `sync_device`, `pair`) and background (`AutoSync`) syncs.
   - Update `detail` per peer and per sync round (`"nas — 320 sent, 1,450 received"`), `completed` / `total` peers (and cell counts in `detail`).
   - Check `cancel` flag between peers and between sync rounds.
3. **Storage Mirror (`files/mirror.rs` + `app/mirror.rs`):**
   - Register a `Mirror` task for both background auto-mirror sweeps and manual `mirror_now`.
   - Seed `total` with initial `pending_mirror_count`, update `completed`, `bytes_transferred`, and `detail` (current volume + skipped/offline peers) after each file.
   - `cancel_task(id)` triggers `mirror.stop` so the active sweep stops immediately and marks the task `Cancelled`.
4. **Import & Organize (`app/storage.rs`):**
   - Register `Import` and `Organize` tasks with progress & cancellation checks between albums/files.

---

## Phase 4: CLI, HTTP API, Desktop & UniFFI

**Modules:**
- `apps/cli/src/commands/artist.rs` *(or `library.rs`)*, `apps/cli/src/http/{library,catalog,tasks}.rs`
- `apps/desktop/src-tauri/src/commands/{library,catalog,tasks}.rs`, `apps/desktop/src-tauri/src/lib.rs`
- `crates/ffi/src/{library,catalog,tasks}.rs`, `crates/ffi/src/lib.rs`

- **CLI:**
  - `dsot artist duplicates` (`--json`)
  - `dsot artist merge <TARGET_ID> <SOURCE_ID>...` (`--json`)
  - `dsot artist enrich <ARTIST_ID> [--provider <NAME>] [--from <PROVIDER:EXTERNAL_ID>] [--overwrite] [--dry-run]` (`--json`)
- **HTTP API** (all behind `require_login`):
  - `GET /api/v1/artists` (returns `ArtistSummary`: flattened `Artist` + `release_count`)
  - `GET /api/v1/artists/duplicates` → `Vec<DuplicateArtistGroup>`
  - `POST /api/v1/artists/merge` → `MergeArtistsReport`
  - `POST /api/v1/artists/{id}/enrich` → `EnrichArtistReport`
  - `GET /api/v1/catalog/artists/search?q=...&provider=...&limit=...` → `CatalogArtistSearchReport`
  - `GET /api/v1/catalog/artists/{provider}/{external_id}` → `CatalogArtistDetails`
  - `GET /api/v1/tasks` → `Vec<TaskInfo>`
  - `POST /api/v1/tasks/{id}/cancel` → `{ "cancelled": bool }`
  - `POST /api/v1/tasks/clear` → `{ "cleared": usize }`
- **Desktop (Tauri) & UniFFI (`crates/ffi`):**
  - Mirror every endpoint/method above with offline tests (`apps/desktop/src-tauri/tests/commands.rs`, `crates/ffi/tests/ffi_facade.rs`).

---

## Phase 5: Web, Desktop & Android UIs + Docs

### 5.1 Web & Desktop (`apps/web`)
- **Fix Modal height ([#1](https://github.com/Davidblkx/dsot/issues/1)):**
  - In `apps/web/src/components/Modal.svelte`, set `height: fit-content; margin: auto; align-content: start;` on `dialog` / `dialog[open]` so WebKitGTK (Tauri) and all browsers size dialogs to their content.
- **Fix wide-screen layout ([#2](https://github.com/Davidblkx/dsot/issues/2)):**
  - In `apps/web/src/components/AppShell.svelte`, center `main` (`width: 100%; max-width: 1120px; margin-inline: auto;`).
  - Expand `main` on the Library route (e.g. `.wide` class with `max-width: 1800px` centered) so the card grid fills wide monitors cleanly while Settings/forms stay readable.
- **Library Card/Grid View ([#3](https://github.com/Davidblkx/dsot/issues/3)):**
  - List / Grid toggle in `LibraryView.svelte`, persisted in `localStorage` (`dsot.library.view`).
  - Grid cards show artist **name** and **release count** (`3 releases`), wrapping cleanly in a dense responsive grid.
- **Artist Aggregator UI ([#4](https://github.com/Davidblkx/dsot/issues/4)):**
  - Accessible from **"Merge & Enrich"** in `LibraryView.svelte` and **"Enrich from catalog"** on `ArtistDetailView.svelte`.
  - **Duplicates & Merge:** Auto-detected duplicate groups with one-click review + manual multi-select of any 2+ artists, primary artist selector, alias/release preview, confirm merge.
  - **Catalog Enrichment:** Search configured catalogs → pick result → field-by-field diff preview (`name`, `sort_name`, `disambiguation`, `mbid`, `aliases`, external ID) with **empty fields pre-checked** and existing fields unchecked (toggleable to overwrite) → apply.
- **Header Activity / Tasks Drawer:**
  - Header button in `AppShell.svelte` with a live running-task count badge (polls every 1.5s while any task is active, slower when idle).
  - Opens an Activity modal/drawer showing running tasks (progress bar when `total` is known, indeterminate bar otherwise, `completed / total`, `detail`, `bytes_transferred`, elapsed time, **Cancel** button) and recent finished tasks (+ **Clear finished** button).

### 5.2 Android (`apps/android`)
- **Library Card/Grid View ([#3](https://github.com/Davidblkx/dsot/issues/3)):**
  - List / Grid toggle in `LibraryScreen.kt` (persisted via `SharedPreferences`), using `LazyVerticalGrid` (`GridCells.Adaptive(160.dp)`) showing artist **name** and **release count**.
- **Artist Aggregator ([#4](https://github.com/Davidblkx/dsot/issues/4)):**
  - **"Merge & Enrich"** action from Library + **"Enrich from catalog"** on `ArtistPane.kt` (suggested duplicates + manual multi-select merge + catalog search & field-by-field enrichment preview).
- **Header Activity / Tasks Sheet:**
  - Top-bar icon button with live running-count badge opening a `ModalBottomSheet` showing active tasks (progress bar, detail, bytes, **Cancel** button) and recent finished tasks (**Clear finished**).
- **Updates Section in Settings:**
  - Displays current app version, **"Check for updates"** button fetching `https://github.com/Davidblkx/dsot/releases/latest/download/latest.json`, SemVer comparison against `BuildConfig.VERSION_NAME`, release notes preview when a newer release exists, and an **"Open GitHub release"** button opening `https://github.com/Davidblkx/dsot/releases/tag/v<version>` in the browser.
- Android unit tests (including SemVer comparison & update checker states) & `:app:lintDebug`.

### 5.3 Documentation (`docs/`)
- Update `docs/guide/` (library & storage/sync guides), `docs/reference/cli.md`, and `docs/reference/http-api.md`.
- Delete `work/thoughts/fix_write.md`.

---

## Verification Matrix

1. **Core & Sync Tests:** `cargo test --workspace` proves ACL-safe `set_permissions` helper, duplicate artist detection, CRDT-safe artist merge across 2 synced Iroh nodes, catalog artist search/lookup/enrichment (offline mocks), `ArtistSummary` release counts, and `TaskRegistry` progress + cancellation for Scan, Sync, and Mirror.
2. **CLI, HTTP API, Desktop & FFI:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo clippy/test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml`.
3. **Web & Android:** `npm --prefix apps/web run check && test && build`, `cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug`.
4. **Docs:** Zero broken relative Markdown links across `docs/`.

---

## Proposed Task Breakdown (`work/tasks/m14/` — After Plan Approval)

1. `001-acl-safe-writes-and-artist-aggregator-core.md` — ACL-safe `set_permissions` in `config/edit.rs` & `files/tags.rs` (delete `work/thoughts/fix_write.md`), `ArtistSummary` with release count, `duplicate_artist_groups`, CRDT-safe `merge_artists`, and unit/sync tests.
2. `002-catalog-artist-search-and-enrichment.md` — `CatalogProvider` artist search & lookup across MusicBrainz, Deezer, and Discogs, `App::search_catalog_artists` / `lookup_catalog_artist` / `enrich_artist`, and offline mock tests.
3. `003-core-task-progress-and-cancellation.md` — In-memory `TaskRegistry` in `App`, live progress + cancellation wired into Storage Scan, Sync (manual & auto), Storage Mirror, Import, and Organize, with unit & integration tests.
4. `004-cli-http-desktop-and-ffi-m14.md` — CLI `dsot artist duplicates|merge|enrich`, HTTP `/api/v1/artists/*`, `/api/v1/catalog/artists/*`, `/api/v1/tasks*`, Desktop Tauri commands, and UniFFI `crates/ffi` bindings + tests.
5. `005-web-desktop-ui-fixes-grid-and-activity.md` — Modal height fix (#1), centered/wide-screen layout (#2), Library card grid view with persistence (#3), and header Activity/Tasks drawer with live progress & Cancel + Vitest tests.
6. `006-web-desktop-artist-aggregator-and-docs.md` — Artist Aggregator UI (suggested duplicates, manual merge, catalog enrichment preview/apply on Web/Desktop) + Vitest tests + `docs/` updates.
7. `007-android-grid-activity-and-artist-aggregator.md` — Android Library adaptive card grid view (#3), top-bar Activity/Tasks bottom sheet with live progress & Cancel, Artist Aggregator merge & catalog enrichment (#4), Settings Updates check + "Open GitHub release" button, and Android unit tests + lint.
