# Task 006: Tauri v2 Desktop App (`apps/desktop`) with In-Process `dsot-core`

- **Milestone Index:** [work/tasks/m6/index.md](./index.md)
- **Parent Plan:** [Plan 006: Milestone 6](../../plans/006-milestone-6-web-and-desktop-apps.md)
- **Depends On:** [Task 002](./002-web-auth-setup-library-and-search.md), [Task 003](./003-web-catalog-and-inbox.md), [Task 004](./004-web-storage-files-and-devices.md), [Task 005](./005-web-settings-config-editor.md)

---

## Objective

Create the cross-platform **Tauri v2 Desktop App** (`apps/desktop`, targeting macOS, Windows, and Linux) wrapping `apps/web/dist` with an in-process `dsot-core` Rust backend, dual console+file `fern` logging, native OS folder picker, and optional remote server connection mode.

---

## Files & Modules in Scope

- `apps/desktop/src-tauri/Cargo.toml` *(new)* — Standalone Tauri v2 Rust crate (NOT added to root `[workspace].members`, so headless `cargo test --workspace` never requires WebKitGTK/GUI system libraries!) depending on `dsot-core = { path = "../../../crates/core" }`, `tauri = "2"`, `tauri-plugin-dialog = "2"`, `serde`, `serde_json`, `tokio`, `log`.
- `apps/desktop/src-tauri/tauri.conf.json` & `capabilities/default.json` *(new)* — Points `frontendDist` to `../../web/dist`, `devUrl` to `http://localhost:5173`, configures app identifier (`pt.davidpires.dsot`), window defaults, and dialog permissions.
- `apps/desktop/src-tauri/src/main.rs` & `lib.rs` *(new)* — Startup initialization: `ConfigLoadOptions::from_system()`, `dsot_core::logging::init` (stderr + `log.file`), `open_device`, `SharedStore`, `LocalStorage::prepare_default_volume`, optional `DsotNode::start`, and clean shutdown on app exit.
- `apps/desktop/src-tauri/src/commands/` *(new)* — Thin Tauri command modules (`library.rs`, `catalog.rs`, `inbox.rs`, `storage.rs`, `devices.rs`, `config.rs`) mirroring `TauriDsotClient` in `apps/web/src/lib/client/tauri.ts`.
- `apps/desktop/package.json` *(new)* — Convenience scripts (`dev`, `build`) invoking `@tauri-apps/cli`.

### Explicit Non-Goals

- Do **not** add `apps/desktop/src-tauri` to root `Cargo.toml` `[workspace].members` (keep server/CLI builds free of WebKitGTK).
- Do **not** duplicate any SQL or business logic inside Tauri commands—delegate everything to `dsot-core`.

---

## Detailed Requirements

1. **In-Process Backend (`DesktopState`):**
   - Holds `SharedStore`, `Arc<RwLock<DsotConfig>>`, `Option<PathBuf>` (`config_path`), `DeviceIdentity`, `Option<Arc<DsotNode>>`, and `Arc<ProviderChain>`.
   - Uses `SharedStore::with_async` so UI calls never block the Tauri main thread.
2. **Command Parity with `TauriDsotClient`:**
   - Every method in `apps/web/src/lib/client/tauri.ts` maps 1:1 to a `#[tauri::command]` returning `Result<T, String>` (or structured JSON error matching `ApiError`).
   - `health` returns `{ mode: "desktop", auth_required: false, setup_required: false, authenticated: true, ... }`.
   - `patch_config` calls `ConfigEditor::apply` and updates in-memory `DsotConfig`.
3. **Hygiene & Modularity:**
   - Keep every Rust file under `apps/desktop/src-tauri/src/` ≤ 300 prod lines, ≤ 80 lines/fn, and zero `.unwrap()`/`.expect()`/`panic!()` in production code.

---

## Acceptance Criteria

- [ ] `apps/desktop/src-tauri` compiles cleanly with `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml` and `cargo clippy --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings` (note in Deviations Log if Linux WebKitGTK dev headers are absent in a headless environment, while ensuring all pure-Rust logic modules compile and pass unit tests!).
- [ ] `TauriDsotClient` command names and payload shapes match `apps/desktop/src-tauri/src/commands/*` 1:1.
- [ ] Root `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` remain unaffected and green.

---

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings
npm --prefix apps/web run check && npm --prefix apps/web run test && npm --prefix apps/web run build
```
