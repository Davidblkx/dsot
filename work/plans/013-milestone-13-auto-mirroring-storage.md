# Plan 013: Milestone 13 — Automatic Storage Mirroring (`auto_mirror`) with Polite Bandwidth Throttling

- **Status:** Approved
- **Tasks:** [work/tasks/m13/index.md](../tasks/m13/index.md)
- **References:**
  - [ADR 004: Digital Audio Files, Storage Volumes, Health/Priority Resolution, and Pluggable Backends](../../docs/adr/004-digital-files-and-storage-backends.md)
  - [Plan 012: Milestone 12 — Network-First P2P Sync](./012-milestone-12-network-sync-and-dangling-files.md)

## Goal

Allow any **managed** storage volume (local NAS folder or S3 bucket) to opt into **`auto_mirror = true`**, automatically pulling every audio asset in the library that is missing from that volume—resilient to intermittent on/off peers (laptops, phones) and polite to device networks via configurable concurrency and bandwidth throttling.

### Definition of Done

1. **Configuration (`[storage]` & per-volume `auto_mirror`):**
   - `auto_mirror: bool` (default `false`) on `[storage.local.<name>]` and `[storage.s3.<name>]`.
     - Setting `auto_mirror = true` on a `read_only` volume emits `ConfigWarning::InvalidValue` and falls back to `false`.
   - Global tuning under `[storage]`:
     - `storage.mirror_max_concurrent: usize` (default `1`, valid range `1..=8`, env `DSOT_STORAGE_MIRROR_MAX_CONCURRENT`).
     - `storage.mirror_max_bytes_per_sec: u64` (default `0` = unlimited, env `DSOT_STORAGE_MIRROR_MAX_BYTES_PER_SEC`).
   - Full `ConfigEditor` (`ConfigPatch`) and `DEFAULT_CONFIG_TEMPLATE` support with live reload in `App::patch_config`.
2. **Core Mirror Engine (`crates/core/src/files/mirror.rs` + `crates/core/src/app/mirror.rs`):**
   - Computes missing assets directly from SQLite (`audio_assets` with `deleted = 0` that have no active copy on the target volume), ordered **newest-first** (descending `EntityId` / UUIDv7 creation time) so newly imported albums mirror immediately.
   - Uses existing priority/health source resolution (local volumes → cache → reachable paired peers via `iroh-blobs` → S3), skipping peers that failed/disconnected during the current sweep so offline devices are never hammered.
   - Applies a lightweight async token-bucket rate limiter when `mirror_max_bytes_per_sec > 0`, and bounds parallelism to `mirror_max_concurrent` (default `1`).
   - Never holds the SQLite lock during network transfers; streams to temp file, verifies BLAKE3 hash, and moves atomically into the volume's `layout` path (or uploads to S3).
   - Background loop inside `App` (when `DsotNode` is running): triggers automatically on `NodeEvent::SyncCompleted`, after startup sync, and on periodic auto-sync sweeps; cleanly cancelled on `App::close()` / `stop_network()`.
   - Exposes live `MirrorStatus` (`enabled_volumes`, `active`, `current_volume`, `completed`, `pending`, `failed_peers`, `bytes_transferred`, `last_run_ms`).
3. **CLI, HTTP API, Desktop & UniFFI:**
   - **CLI:** `dsot storage mirror [--volume <NAME>]` (manual one-shot mirror sweep) and `auto_mirror` / pending count in `dsot storage status`.
   - **HTTP API:** `GET /api/v1/storage/mirror/status` and `POST /api/v1/storage/mirror` (`{ "volume": null | "..." }`).
   - **Desktop (`apps/desktop/src-tauri`) & UniFFI (`crates/ffi`):** `mirror_status` and `mirror_now` delegating to `App`.
4. **Web, Desktop & Android UIs + Docs:**
   - **Storage view** (Web, Desktop, Android): live mirror status panel (active/idle, completed/pending counts, offline peers, **"Mirror Now"** button) and `auto_mirror` badge on volume cards.
   - **Settings → Storage** (Web, Desktop, Android): `auto_mirror` toggle on managed local & S3 volumes + `mirror_max_concurrent` and bandwidth limit (`MB/s`, `0` = unlimited) controls.
   - **Docs:** Update `docs/guide/storage.md` and `docs/reference/{cli,configuration,http-api}.md`.

### Explicit Non-Goals

- Selective mirror filters (e.g., `pinned`-only or codec-specific mirroring — Milestone 13 mirrors **all** library assets cleanly; filters can be added later if needed).
- Sender-side upload throttling protocol changes (pull-side throttling works immediately across all existing devices with zero wire-protocol changes).
- Resuming mid-file byte ranges across disconnects (each track is a few MB–tens of MB; atomic per-file retry with BLAKE3 verification is simpler and guaranteed corruption-free).

---

## Phase 1: Storage Mirror Configuration (`crates/core/src/config/`)

**Modules:** `crates/core/src/config/storage.rs`, `crates/core/src/config/storage/parse.rs`, `crates/core/src/config/{extract,template}.rs`, `crates/core/src/config/edit/`

- Add `pub auto_mirror: bool` (default `false`) to `LocalVolumeConfig` and `S3BackendConfig`.
  - Validate: if `mode == StorageMode::ReadOnly && auto_mirror`, emit `ConfigWarning::InvalidValue` and force `auto_mirror = false`.
- Add `pub mirror_max_concurrent: usize` (default `1`, range `1..=8`) and `pub mirror_max_bytes_per_sec: u64` (default `0`) to `StorageConfig`.
- Wire `DSOT_STORAGE_MIRROR_MAX_CONCURRENT` and `DSOT_STORAGE_MIRROR_MAX_BYTES_PER_SEC`, `DEFAULT_CONFIG_TEMPLATE`, and `ConfigEditor` (`StoragePatch`, `LocalVolumePatch`, `S3BackendPatch`).

---

## Phase 2: Core Mirror Engine, Rate Limiter & Background Runner (`crates/core`)

**Modules:** `crates/core/src/files/mirror.rs` *(new)*, `crates/core/src/files/throttle.rs` *(new)*, `crates/core/src/app/mirror.rs` *(new)*, `crates/core/src/app/mod.rs`, `crates/core/src/app/config.rs`

- **Token-bucket throttle (`throttle.rs`):** Small, zero-dependency async `BandwidthLimiter` (`acquire(bytes)` sleeping smoothly when `bytes_per_sec > 0`, instant no-op when `0`).
- **Missing-asset query (`mirror.rs`):**
  - For a target `managed` volume (local or S3), find all `audio_assets` (`deleted = 0`) lacking an active copy on that volume, ordered by `id DESC` (UUIDv7 = newest-first!).
  - Filter to assets that have at least one known source location (another local volume, cache, paired peer, or S3 bucket).
- **Sweep execution (`mirror_volume`):**
  - Tracks a per-sweep `HashSet<EndpointId>` of unreachable/disconnected peers; if a peer fails to connect or drops mid-transfer, mark it failed for the remainder of the sweep and try any alternative source for remaining assets.
  - Bounds concurrency to `mirror_max_concurrent` (using a `tokio::sync::Semaphore` / `FuturesUnordered` or sequential loop when `1`).
  - Streams through `BandwidthLimiter`, verifies BLAKE3, places atomically into the target volume's `layout` path (reusing `files::sync_to` / `placing` / S3 upload!), and updates live `MirrorStatus` atomically after each file.
- **Background runner (`app/mirror.rs`):**
  - Subscribes to `DsotNode::subscribe()` (`NodeEvent::SyncCompleted`) and a `Notify` trigger (fired after startup sync, periodic auto-sync, and manual `mirror_now`).
  - Only runs when ≥ 1 volume has `auto_mirror = true`; serializes sweeps cleanly with `try_lock` so triggers coalesce.
- **Integration tests (`crates/core/tests/file_mirror.rs`):**
  - 2-node Iroh test: `laptop` imports/scans files, pairs & syncs with `nas` (`auto_mirror = true`), assert `nas` automatically downloads all missing audio files into its managed volume!
  - Offline/resumable test: `laptop` goes offline, `nas` sweep records offline peer cleanly without crashing; `laptop` comes back online and syncs → `nas` finishes mirroring remaining files!
  - Bandwidth limiter unit test verifying pacing behavior.

---

## Phase 3: CLI, HTTP API, Desktop & UniFFI

**Modules:** `apps/cli/src/commands/storage.rs`, `apps/cli/src/http/storage.rs`, `apps/desktop/src-tauri/src/commands/storage.rs`, `apps/desktop/src-tauri/src/lib.rs`, `crates/ffi/src/`

- **CLI:** `dsot storage mirror [--volume <NAME>]` (runs a one-shot mirror sweep and prints completed/skipped/bytes report; supports `--json`), plus `auto_mirror` and pending count in `dsot storage status`.
- **HTTP API:** `GET /api/v1/storage/mirror/status` and `POST /api/v1/storage/mirror` (`{ "volume": null | "..." }`), both behind `require_login`.
- **Desktop & UniFFI:** `mirror_status` and `mirror_now` commands/methods + offline tests.

---

## Phase 4: Web, Desktop & Android UIs + Docs

**Modules:** `apps/web/`, `apps/android/`, `docs/`

- **Web & Desktop (`apps/web`):**
  - `DsotClient`: `mirrorStatus()` and `mirrorNow(volume?)`.
  - `StorageView.svelte`: Mirror status card (active/idle, completed/pending counts, offline peers, **"Mirror Now"** button, auto-polling while active) + `auto_mirror` badge on volumes.
  - `Settings → Storage` (`Volumes.svelte` + `patch.ts`): `auto_mirror` toggle for managed local & S3 volumes, plus `mirror_max_concurrent` and bandwidth cap (`MB/s`, `0` = unlimited).
  - Vitest tests covering mirror status/trigger and `ConfigPatch` serialization.
- **Android (`apps/android`):**
  - `StorageScreen` / `StorageViewModel`: Mirror status summary + **"Mirror Now"** button.
  - `Settings → Storage` & `ConfigPatchBuilder`: `auto_mirror` toggle + mirror concurrency/bandwidth fields + unit tests.
- **Docs:** Update `docs/guide/storage.md` (dedicated "Automatic NAS / Archive Mirroring" section) and `docs/reference/{cli,configuration,http-api}.md`.

---

## Verification Matrix

1. **Core & Iroh Mirror Tests:** `cargo test --workspace` proves 2-node automatic mirroring on `SyncCompleted`, offline peer failover/resume, `read_only` volume rejection, newest-first ordering, and bandwidth limiter pacing.
2. **CLI, HTTP API, Desktop & FFI:** `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo clippy/test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml`.
3. **Web & Android:** `npm --prefix apps/web run check && test && build`, `cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug`.
4. **Docs:** Zero broken relative Markdown links across `docs/`.

---

## Proposed Task Breakdown (`work/tasks/m13/` — After Plan Approval)

1. `001-mirror-config-and-throttle.md` — Per-volume `auto_mirror` (local + S3, rejected on `read_only`), `mirror_max_concurrent`, `mirror_max_bytes_per_sec`, `ConfigEditor`, and `BandwidthLimiter` unit tests.
2. `002-mirror-engine-and-background-runner.md` — `crates/core/src/files/mirror.rs` (newest-first missing-asset sweep, peer failover, atomic placement/S3 upload), `crates/core/src/app/mirror.rs` (`SyncCompleted` + periodic runner, live `MirrorStatus`), and 2-node Iroh integration tests.
3. `003-cli-http-desktop-and-ffi-mirror.md` — `dsot storage mirror` + `status` updates, HTTP `/api/v1/storage/mirror*`, Tauri Desktop commands, and UniFFI `crates/ffi` bindings + tests.
4. `004-web-desktop-android-mirror-ui-and-docs.md` — Storage mirror status card + "Mirror Now" + Settings controls in `apps/web` and `apps/android`, Vitest & Android unit tests, and `docs/` updates.
