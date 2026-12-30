# Task 002: Automatic Sync Engine & `[network]` Auto-Sync Config (`crates/core`)

- **Milestone Index:** [work/tasks/m12/index.md](./index.md)
- **Parent Plan:** [Plan 012: Milestone 12](../../plans/012-milestone-12-network-sync-and-dangling-files.md)
- **Depends On:** [Task 001](./001-replace-on-join-and-network-sync.md)

---

## Objective

Add `[network]` auto-sync settings (`auto_sync_on_start = true`, `auto_sync_interval_secs = 900`, `auto_sync_debounce_secs = 10`) with `ConfigEditor` support, and implement `crates/core/src/app/auto_sync.rs` so `dsot serve`, Desktop, and Android (while open) automatically sync on startup, every 15 minutes, and debounced after local catalog edits.

---

## Files & Modules in Scope

- `crates/core/src/config/mod.rs` — Add `auto_sync_on_start: bool` (`true`), `auto_sync_interval_secs: u64` (`900`), `auto_sync_debounce_secs: u64` (`10`) to `NetworkConfig`.
- `crates/core/src/config/{extract,template}.rs` & `crates/core/src/config/edit/` — Wire extraction, `DSOT_NETWORK_AUTO_SYNC_*` env overrides, `DEFAULT_CONFIG_TEMPLATE` docs, and `NetworkPatch` in `ConfigEditor`.
- `crates/core/src/app/auto_sync.rs` *(new)* — Background auto-sync runner (`AutoSyncHandle`) started alongside `DsotNode` and cancelled cleanly on `App::close()` / `stop_network()`.
- `crates/core/src/app/` — Call `self.notify_local_change()` after local write operations (library CRUD, catalog import, inbox mutations, file scan/import/organize, device unpair) to wake the debouncer; reload auto-sync settings cleanly in `App::patch_config` without requiring a full restart!

### Explicit Non-Goals

- Do **not** run auto-sync during short-lived one-shot CLI commands (only when `App` / `DsotNode` stays running, i.e., `dsot serve`, Desktop, Android while open).
- Do **not** implement Android background `WorkManager` wakeups when the app is closed.

---

## Detailed Requirements

1. **Configuration Defaults:**
   - `network.auto_sync_on_start = true`
   - `network.auto_sync_interval_secs = 900` (15 minutes; `0` disables periodic sync)
   - `network.auto_sync_debounce_secs = 10` (10 seconds; `0` disables write-triggered sync)
2. **Coalescing & Non-Overlapping Background Sync (`auto_sync.rs`):**
   - Uses a `watch` channel for clean shutdown and a `Notify` for local writes.
   - **Startup:** If `auto_sync_on_start` is true and the device has ≥ 1 paired peer, runs one background `sync_network()` shortly after `DsotNode` starts.
   - **Periodic:** Every `auto_sync_interval_secs` (when `> 0`), runs background `sync_network()` if paired peers exist.
   - **Debounced writes:** When `notify_local_change()` fires (and `auto_sync_debounce_secs > 0`), waits `auto_sync_debounce_secs` of quiet (resetting timer on burst edits like importing an album!) before running a single `sync_network()`.
   - Uses `try_lock` on `App`'s `sync_lock` for background ticks so a background sync never blocks or overlaps a manual sync.
   - Logs concise `info`/`debug` messages (never noisy errors when peers are simply offline!).

---

## Acceptance Criteria

- [x] `NetworkConfig` defaults, TOML parsing, `DSOT_NETWORK_AUTO_SYNC_*` env overrides, `DEFAULT_CONFIG_TEMPLATE`, and `ConfigEditor` (`NetworkPatch`) all pass unit tests.
- [x] `App::patch_config` updates auto-sync settings live (`restart_required = false` when only auto-sync settings change).
- [x] Unit/integration tests verify: startup sync fires when enabled, burst local edits coalesce into a single debounced sync, `0` disables periodic/debounced sync, and cancellation stops the background task cleanly.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace` pass cleanly.

---

## Verification

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
