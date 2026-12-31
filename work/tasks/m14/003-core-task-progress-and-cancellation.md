# Task 003: Core Activity / Task Progress Registry & Cancellation (`crates/core`)

- **Index:** [work/tasks/m14/index.md](./index.md)
- **Parent Plan:** [Plan 014](../../plans/014-milestone-14-artist-aggregator-library-polish.md)
- **Depends On:** None

## Scope

### In Scope
1. **In-memory `TaskRegistry` (`crates/core/src/app/tasks.rs` *(new)* + `crates/core/src/app/mod.rs`):**
   - Public types (re-exported from `dsot_core::app`):
     - `TaskKind`: `Sync`, `Scan`, `Mirror`, `Import`, `Organize` (snake_case serde).
     - `TaskStatus`: `Running`, `Completed`, `Failed`, `Cancelled` (snake_case serde).
     - `TaskInfo`: `id: u64`, `kind: TaskKind`, `title: String`, `status: TaskStatus`, `completed: u64`, `total: Option<u64>`, `unit: String`, `detail: Option<String>`, `bytes_transferred: Option<u64>`, `cancellable: bool`, `started_at_ms: i64`, `finished_at_ms: Option<i64>`, `error: Option<String>`.
   - `TaskHandle` with RAII drop guard (if dropped while still `Running`, marks `Failed` or `Cancelled` cleanly so tasks never leak in `Running`), plus `.set_total()`, `.set_completed()`, `.advance()`, `.set_detail()`, `.add_bytes()`, `.is_cancelled()`, `.finish()`, `.fail(msg)`, `.cancel()`.
   - Optional cancel hook callback (e.g. for `Mirror` to signal `mirror.stop`).
   - Bounded finished history (keep all active tasks + up to 20 most recent finished tasks).
   - `App` methods:
     - `App::tasks(&self) -> Vec<TaskInfo>` (active first, then recent finished newest-first)
     - `App::cancel_task(&self, id: u64) -> bool`
     - `App::clear_finished_tasks(&self) -> usize`
2. **Wire progress & cancellation into long-running operations:**
   - **Storage Scan (`crates/core/src/files/scanner.rs`, `crates/core/src/app/storage.rs`):**
     - Add an optional progress/cancel observer (or `ScanObserver` / callback struct) to `scan_volumes` (keeping a default no-op for CLI/existing callers).
     - Perform a fast candidate-file count pass per volume to set `total`, then report `completed` and `detail` (e.g. `"default — 142 added, 3 updated"`) throttled so scanning 28k files has negligible overhead.
     - Check cancellation between files; if cancelled, stop scanning cleanly and mark task `Cancelled`.
   - **Sync (`crates/core/src/sync/session.rs`, `crates/core/src/network/mod.rs`, `crates/core/src/app/devices.rs`, `crates/core/src/app/auto_sync.rs`):**
     - Track manual (`sync_network`, `sync_device`, `pair`) and background (`AutoSync`) syncs as `TaskKind::Sync`.
     - Update `total` (peer count), `completed` (peers finished), and `detail` (current peer name + cells sent/received as rounds progress).
     - Check cancellation between peers and between sync rounds.
   - **Storage Mirror (`crates/core/src/files/mirror.rs`, `crates/core/src/app/mirror.rs`):**
     - Track both background auto-mirror sweeps and manual `mirror_now` as `TaskKind::Mirror`.
     - Seed `total` from initial pending count, update `completed`, `bytes_transferred`, and `detail` (current volume + offline peers) after each file.
     - Cancelling the mirror task triggers `mirror.stop` and marks the task `Cancelled`.
   - **Import & Organize (`crates/core/src/app/storage.rs`):**
     - Register `TaskKind::Import` and `TaskKind::Organize` tasks with progress updates and cancellation checks between albums/files.

### Non-Goals
- Persisting tasks in SQLite across restarts.
- HTTP / Desktop / FFI / UI wiring (Tasks 004–007).

## Acceptance Criteria & Edge Cases
- Dropping a `TaskHandle` without calling `.finish()` never leaves a task stuck in `Running`.
- Finished task list stays bounded at ≤ 20 entries; `clear_finished_tasks()` removes only non-running tasks and returns the count removed.
- `cancel_task(unknown_id)` or cancelling an already-finished task returns `false` without error.
- Unit/integration tests verify:
  - Scan task populates `total`, advances `completed`, and stops cleanly when cancelled mid-scan.
  - Mirror task tracks `completed`, `total`, `bytes_transferred`, and stops immediately when cancelled via `App::cancel_task`.
  - Sync task reports peer/cell progress and transitions to `Completed`.

## Verification Commands
```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p dsot-core
```
