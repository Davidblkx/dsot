# Task 003: CLI, HTTP API, Tauri Desktop & UniFFI Mirror Bindings

- **Milestone Index:** [work/tasks/m13/index.md](./index.md)
- **Parent Plan:** [Plan 013: Milestone 13](../../plans/013-milestone-13-auto-mirroring-storage.md)
- **Depends On:** [Task 002](./002-mirror-engine-and-background-runner.md)

---

## Objective

Expose storage mirroring and live `MirrorStatus` across **CLI (`apps/cli`)**, **HTTP API (`apps/cli/src/http/`)**, **Tauri Desktop (`apps/desktop/src-tauri`)**, and **UniFFI (`crates/ffi`)**, with automated tests for each layer.

---

## Files & Modules in Scope

- `apps/cli/src/commands/storage.rs` — Add `dsot storage mirror [--volume <NAME>]` (one-shot sweep with `--json` support) and show `auto_mirror` + pending count in `dsot storage status`.
- `apps/cli/src/http/storage.rs` — Add `GET /api/v1/storage/mirror/status` and `POST /api/v1/storage/mirror` (`{ "volume": null | "..." }`), both behind `require_login`, plus offline router tests.
- `apps/desktop/src-tauri/src/commands/storage.rs` & `src/lib.rs` — Add `mirror_status` and `mirror_now(volume: Option<String>)` Tauri commands registered in `handler()`.
- `crates/ffi/src/` — Add `FfiMirrorStatus`, `FfiMirrorReport`, `DsotApp::{mirror_status, mirror_now}`, and offline test in `crates/ffi/tests/ffi_facade.rs`.

### Explicit Non-Goals

- Do **not** build Svelte or Android UI views yet (Task 004).
- Keep `apps/desktop/src-tauri/tests/commands.rs` (`the_interface_and_the_app_have_the_same_commands`) green.

---

## Acceptance Criteria

- [x] `dsot storage mirror [--volume <NAME>]` and `dsot storage status` work cleanly (human and `--json` output).
- [x] `GET /api/v1/storage/mirror/status` and `POST /api/v1/storage/mirror` require auth and pass HTTP router tests.
- [x] `apps/desktop/src-tauri` passes `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked`.
- [x] `crates/ffi` passes `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings`.

---

## Verification

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo clippy --locked --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
```
