# Task 001: Mirror Configuration & Async Bandwidth Limiter (`crates/core`)

- **Milestone Index:** [work/tasks/m13/index.md](./index.md)
- **Parent Plan:** [Plan 013: Milestone 13](../../plans/013-milestone-13-auto-mirroring-storage.md)

---

## Objective

Add per-volume `auto_mirror` (on `LocalVolumeConfig` and `S3BackendConfig`, rejected on `read_only` volumes) and global `[storage]` mirror tuning (`mirror_max_concurrent`, `mirror_max_bytes_per_sec`) with `ConfigEditor` + env override support, plus a lightweight async `BandwidthLimiter` in `crates/core/src/files/throttle.rs`.

---

## Files & Modules in Scope

- `crates/core/src/config/storage.rs` & `crates/core/src/config/storage/parse.rs` — Add `pub auto_mirror: bool` (default `false`) to `LocalVolumeConfig` and `S3BackendConfig`, and `pub mirror_max_concurrent: usize` (default `1`, valid `1..=8`) and `pub mirror_max_bytes_per_sec: u64` (default `0`) to `StorageConfig`.
- `crates/core/src/config/{extract,template}.rs` & `crates/core/src/config/edit/` — Wire `DSOT_STORAGE_MIRROR_MAX_CONCURRENT`, `DSOT_STORAGE_MIRROR_MAX_BYTES_PER_SEC`, `DEFAULT_CONFIG_TEMPLATE`, and `ConfigEditor` patches (`StoragePatch`, `LocalVolumePatch`, `S3BackendPatch`).
- `crates/core/src/files/throttle.rs` *(new)* & `crates/core/src/files/mod.rs` — Zero-dependency async token-bucket `BandwidthLimiter`.

### Explicit Non-Goals

- Do **not** implement the mirror sweep or background runner yet (Task 002).

---

## Detailed Requirements

1. **Config Validation (ADR 002 resilient semantics):**
   - `auto_mirror = true` on a `read_only` local or S3 volume must emit `ConfigWarning::InvalidValue` and fall back to `false`.
   - `mirror_max_concurrent` outside `1..=8` emits `ConfigWarning::InvalidValue` and falls back to `1`.
   - `mirror_max_bytes_per_sec = 0` means unlimited.
2. **`BandwidthLimiter` (`crates/core/src/files/throttle.rs`):**
   - `BandwidthLimiter::new(bytes_per_sec: u64)` (`Clone`-able via `Arc<Mutex<...>>` so concurrent transfers share the same global cap!).
   - `pub async fn acquire(&self, bytes: u64)`: returns immediately when `bytes_per_sec == 0`; otherwise computes wait duration from token bucket refill without holding the mutex across `.await`, then `tokio::time::sleep`s.
   - Unit tests verify `0` is instant and a capped limiter paces bursts accurately (using `tokio::time::pause()` so tests run in milliseconds!).

---

## Acceptance Criteria

- [ ] `StorageConfig`, `LocalVolumeConfig`, `S3BackendConfig`, `DSOT_STORAGE_MIRROR_*` env vars, `DEFAULT_CONFIG_TEMPLATE`, and `ConfigEditor` all pass unit tests (including rejecting `auto_mirror = true` on `read_only`).
- [ ] `BandwidthLimiter` unit tests pass deterministically offline.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace` pass cleanly.

---

## Verification

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
