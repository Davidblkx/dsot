# Task 004: HTTP API, Tauri Desktop Commands & UniFFI Bindings

- **Milestone Index:** [work/tasks/m12/index.md](./index.md)
- **Parent Plan:** [Plan 012: Milestone 12](../../plans/012-milestone-12-network-sync-and-dangling-files.md)
- **Depends On:** [Task 002](./002-auto-sync-engine-and-config.md), [Task 003](./003-dangling-physical-files-core-and-cli.md)

---

## Objective

Expose `pair(ticket, replace)`, `sync_network`, `find_dangling_files`, and `delete_dangling_files` cleanly across **HTTP API (`apps/cli`)**, **Tauri Desktop (`apps/desktop/src-tauri`)**, and **UniFFI (`crates/ffi`)**, including structured `library_not_empty` error responses and offline tests.

---

## Files & Modules in Scope

- `apps/cli/src/http/devices.rs`, `storage.rs`, `error.rs` —
  - `POST /api/v1/devices/pair`: accept `{ "ticket": "...", "replace": false }` (default `false`); map `DsotError::LibraryNotEmpty { summary, .. }` to `409 Conflict` with `{ "error": { "code": "library_not_empty", "message": "...", "details": { "artists": ..., "release_groups": ..., "releases": ..., "recordings": ..., "paired_devices": ... } } }`.
  - `POST /api/v1/sync`: return `NetworkSyncReport` (or `Vec<SyncOutcome>` / structured report consistent with existing clients—document exact JSON shape in Deviations Log if adjusted).
  - `GET /api/v1/storage/dangling` (optional `?volume=...`) → `DanglingFilesReport`.
  - `POST /api/v1/storage/dangling/delete` (`{ "files": [{ "volume": "...", "relative_path": "..." }] }`) → `DeleteDanglingReport`.
- `apps/desktop/src-tauri/src/commands/{devices,storage}.rs`, `src/error.rs`, `src/lib.rs` —
  - Update `pair_device(ticket: String, replace: bool)` (preserving structured `library_not_empty` error details!).
  - Add `find_dangling_files(volume: Option<String>)` and `delete_dangling_files(files: Vec<DanglingFileRef>)` registered in `handler()`.
- `crates/ffi/src/` —
  - Update `pair_device(ticket: String, replace: bool)` with structured `FfiError::LibraryNotEmpty` (carrying summary counts or message).
  - Add `find_dangling_files`, `delete_dangling_files`, and `core_version() -> String` (for Android Settings version display!).
  - Add offline FFI tests in `crates/ffi/tests/ffi_facade.rs`.

### Explicit Non-Goals

- Do **not** build Web or Android UI screens yet (Tasks 005 and 006).
- Note: Keep `apps/desktop/src-tauri/tests/commands.rs` (`the_interface_and_the_app_have_the_same_commands`) green—add thin `tauri.ts` stubs if needed or coordinate cleanly.

---

## Acceptance Criteria

- [ ] `POST /api/v1/devices/pair` returns `409` with `code: "library_not_empty"` and counts when `replace: false` on a non-empty store, and succeeds when `replace: true`.
- [ ] `GET /api/v1/storage/dangling` and `POST /api/v1/storage/dangling/delete` require auth and pass offline HTTP router tests.
- [ ] `apps/desktop/src-tauri` passes `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked`.
- [ ] `crates/ffi` passes `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings`.

---

## Verification

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo clippy --locked --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
```
