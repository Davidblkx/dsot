# Task 001: UniFFI Core Facade (`crates/ffi`) & Android NDK Build Script

- **Milestone Index:** [work/tasks/m7/index.md](./index.md)
- **Parent Plan:** [Plan 007: Milestone 7](../../plans/007-milestone-7-android-and-ffi.md)
- **Depends On:** Milestone 5 complete

---

## Objective

Create the `crates/ffi` (`dsot-ffi`) UniFFI bridge crate exposing an FFI-safe `DsotApp` facade over `dsot-core` (library CRUD, FTS5 search, multi-provider catalog search/import, inbox, storage scan/organize/import, device pairing & sync, comment-preserving `ConfigEditor`, and dual logging), with full offline Rust tests and a `scripts/build-android-ffi.sh` cross-compilation script.

---

## Files & Modules in Scope

- `Cargo.toml` — Add `"crates/ffi"` to `[workspace].members` and add `uniffi = { version = "0.29", features = ["cli"] }` (or latest 0.29.x) to `[workspace.dependencies]`.
- `crates/ffi/Cargo.toml` *(new)* — `name = "dsot-ffi"`, `crate-type = ["cdylib", "staticlib", "rlib"]`, binary `uniffi-bindgen` (small wrapper calling `uniffi::uniffi_bindgen_main()`), depending on `dsot-core`, `uniffi`, `tokio`, `serde_json`, `thiserror`, `log`.
- `crates/ffi/src/lib.rs` *(new)* — `uniffi::setup_scaffolding!();` and module wiring.
- `crates/ffi/src/error.rs` *(new)* — `#[derive(Debug, thiserror::Error, uniffi::Error)] pub enum FfiError` mapping `DsotError` cleanly.
- `crates/ffi/src/dto.rs` *(new)* — `#[derive(uniffi::Record)]` / `#[derive(uniffi::Enum)]` DTOs for artists, release groups, releases, tracks, search results, catalog candidates, inbox items, storage status, devices, sync stats.
- `crates/ffi/src/app.rs` (split into `app.rs` + `app_library.rs` + `app_ops.rs` as needed to stay ≤ 300 prod lines/file!) — `#[derive(uniffi::Object)] pub struct DsotApp`.
- `crates/ffi/tests/ffi_facade.rs` *(new)* — Offline Rust integration tests exercising `DsotApp` end-to-end.
- `scripts/build-android-ffi.sh` *(new, executable)* — Runs `cargo ndk` for `arm64-v8a`, `armeabi-v7a`, `x86_64` and generates Kotlin bindings via `cargo run -p dsot-ffi --bin uniffi-bindgen`.

### Explicit Non-Goals

- Do **not** add `uniffi` or Android dependencies to `crates/core`.
- Do **not** scaffold `apps/android` yet (Task 002).

---

## Detailed Requirements

1. **`DsotApp` Lifecycle:**
   - `DsotApp::open(data_dir: String, config_path: Option<String>) -> Result<Arc<Self>, FfiError>`: loads config via `ConfigLoadOptions`, opens `DeviceIdentity` + `DsotStore` (`SharedStore`), prepares default volume, builds `tokio::runtime::Runtime` (bounded 2–4 worker threads for mobile), initializes `ProviderChain`.
   - `init_logging(level: String, file_path: Option<String>) -> Result<(), FfiError>` (calls `dsot_core::logging::init`).
   - `start_network(&self)` / `stop_network(&self)` managing `Option<DsotNode>` cleanly on mobile lifecycle transitions.
2. **Complete Service Coverage:**
   - Library & Search: `search`, `list_artists`, `get_artist`, `create_artist`, `update_artist`, `delete_artist`, `add_artist_alias`, `list_release_groups`, `list_releases`, `list_tracks`.
   - Catalog: `catalog_providers`, `catalog_search`, `catalog_import`.
   - Inbox: `list_inbox`, `create_inbox`, `resolve_inbox`, `fail_inbox`, `reopen_inbox`, `delete_inbox`.
   - Storage & Files: `storage_status`, `storage_scan`, `storage_organize`, `list_files`, `import_directory`, `cache_stats`, `cache_prune`.
   - Devices & Sync: `device_info`, `list_devices`, `create_pairing_ticket`, `pair_device`, `unpair_device`, `sync_now`.
   - Config: `get_config_json() -> Result<String, FfiError>` (redacted `DsotConfig` + `warnings`), `patch_config_json(patch_json: String) -> Result<String, FfiError>` (via `ConfigEditor::apply`).
3. **Code Hygiene:**
   - Remember `crates/core/tests/code_hygiene.rs` checks ALL `crates/*/src/*.rs` files (≤ 300 prod / ≤ 500 total lines, ≤ 80 lines/fn, zero `unwrap`/`expect` in prod)! Split `crates/ffi/src/` into focused submodules from day one.

---

## Acceptance Criteria

- [ ] `crates/ffi` builds cleanly as `rlib` + `cdylib` and passes `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings`.
- [ ] `crates/ffi/tests/ffi_facade.rs` tests `DsotApp` lifecycle, library CRUD, FTS5 search, inbox, storage status/scan, and `patch_config_json` offline.
- [ ] `cargo run -p dsot-ffi --bin uniffi-bindgen -- --help` works and `scripts/build-android-ffi.sh` is well-documented and shellcheck-clean.

---

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```
