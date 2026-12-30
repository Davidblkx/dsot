# Task 002: Core Mirror Engine & Background Runner (`crates/core`)

- **Milestone Index:** [work/tasks/m13/index.md](./index.md)
- **Parent Plan:** [Plan 013: Milestone 13](../../plans/013-milestone-13-auto-mirroring-storage.md)
- **Depends On:** [Task 001](./001-mirror-config-and-throttle.md)

---

## Objective

Implement the core newest-first storage mirror engine (`crates/core/src/files/mirror.rs`) and `App`'s event-driven + periodic background mirror runner (`crates/core/src/app/mirror.rs`) with live `MirrorStatus` and 2-node Iroh integration tests.

---

## Files & Modules in Scope

- `crates/core/src/files/mirror.rs` *(new)* & `crates/core/src/files/mod.rs` — `MirrorStatus`, `MirrorReport`, `missing_assets_for_volume`, `mirror_volume` (newest-first, peer failover, `BandwidthLimiter`, bounded concurrency, atomic placement / S3 upload).
- `crates/core/src/app/mirror.rs` *(new)*, `crates/core/src/app/mod.rs`, `crates/core/src/app/config.rs`, `crates/core/src/app/auto_sync.rs` — Background mirror loop triggered on `NodeEvent::SyncCompleted`, startup/periodic sync, and manual `App::mirror_now(volume: Option<String>)`; expose `App::mirror_status() -> MirrorStatus`; live-reload mirror settings in `App::patch_config`.
- `crates/core/tests/file_mirror.rs` *(new)* — 2-node Iroh integration tests (automatic mirroring on sync, offline peer failover & resume when peer reconnects, `read_only` refusal, newest-first ordering).

### Explicit Non-Goals

- Do **not** wire CLI, HTTP, Desktop, or FFI endpoints yet (Task 003).
- Do **not** hold the SQLite store lock while streaming bytes over Iroh or S3.

---

## Detailed Requirements

1. **Missing-Asset Query (`newest-first`):**
   - Query active (`deleted = 0`) `audio_assets` ordered by `id DESC` (UUIDv7 = newest-first) that do NOT yet have an active copy on the target managed volume (check `local_files` for local volumes, `file_locations` for S3).
   - Provide a fast `pending_mirror_count(store, storage, volume)` helper for `storage status` and `MirrorStatus`.
2. **Peer Failover & Resumability:**
   - Maintain a per-sweep `HashSet<EndpointId>` of unreachable/dropped peers so if a laptop or phone goes offline mid-sweep, the engine skips that peer for the rest of the sweep (still trying any other online peer or S3 bucket that has the asset!).
   - Stream each file via `BandwidthLimiter` (using `storage.mirror_max_bytes_per_sec`), verify BLAKE3, and place atomically into the volume's `layout` path (or upload to S3). Clean up any partial temp file on error.
3. **Background Runner & Live `MirrorStatus`:**
   - `MirrorStatus`:
     ```rust
     #[derive(Debug, Clone, Default, Serialize)]
     pub struct MirrorStatus {
         pub enabled_volumes: Vec<String>,
         pub active: bool,
         pub current_volume: Option<String>,
         pub completed: usize,
         pub pending: usize,
         pub failed_peers: Vec<String>,
         pub bytes_transferred: u64,
         pub last_run_ms: Option<i64>,
     }
     ```
   - Runs automatically when `DsotNode` is active and ≥ 1 volume has `auto_mirror = true`; serializes sweeps with a `mirror_lock` so concurrent `SyncCompleted` events coalesce cleanly; cancels cleanly on `App::close()` / `stop_network()`.

---

## Acceptance Criteria

- [x] 2-node Iroh test: `laptop` scans files, pairs & syncs with `nas` (`auto_mirror = true`), and `nas` automatically mirrors all missing audio files into its managed volume with verified BLAKE3 hashes.
- [x] Offline/resume test: `laptop` stops networking mid-way / before sweep → `nas` records offline peer cleanly without crashing; `laptop` reconnects & syncs → `nas` mirrors remaining files automatically.
- [x] `App::patch_config` toggles `auto_mirror` and tuning live without requiring a restart (`restart_required` unchanged for local mirror tuning).
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace` pass cleanly (including `code_hygiene.rs`).

---

## Verification

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
