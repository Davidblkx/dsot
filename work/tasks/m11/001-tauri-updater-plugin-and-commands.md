# Task 001: Tauri Updater Plugin, Config & Rust Commands (`apps/desktop`)

- **Milestone Index:** [work/tasks/m11/index.md](./index.md)
- **Parent Plan:** [Plan 011: Milestone 11](../../plans/011-milestone-11-desktop-auto-updates.md)

---

## Objective

Wire `tauri-plugin-updater` and `tauri-plugin-process` into `apps/desktop/src-tauri`, configure `tauri.conf.json` with DSOT's Minisign public key and GitHub Releases `latest.json` endpoint, and implement `check_for_update` and `install_update` Tauri commands (including Linux `.deb` detection and clean `DesktopState::close()` before restart).

---

## Files & Modules in Scope

- `apps/desktop/src-tauri/Cargo.toml` & `Cargo.lock` — Add `tauri-plugin-updater = "2"` and `tauri-plugin-process = "2"` (keeping `features = []` style consistent with `tauri`/`tauri-build`).
- `apps/desktop/src-tauri/tauri.conf.json` — Enable `bundle.createUpdaterArtifacts = true` and add `plugins.updater`:
  ```json
  "plugins": {
    "updater": {
      "pubkey": "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDFBRTk5RjA4NDZDOTREQjcKUldTM1RjbEdDSi9wR21BenpIaXE3OGRoTDlvY0pOT0NLNmhTZmZWTk5ZVXlqY1FQdFBRcEZiTncK",
      "endpoints": [
        "https://github.com/Davidblkx/dsot/releases/latest/download/latest.json"
      ]
    }
  }
  ```
- `apps/desktop/src-tauri/src/commands/updater.rs` *(new)* — `UpdateInfo`, `can_install_in_place`, `check_for_update`, `install_update`, plus unit tests.
- `apps/desktop/src-tauri/src/commands/mod.rs` & `src/lib.rs` — Register `tauri_plugin_updater::Builder::new().build()` and `tauri_plugin_process::init()`, and add `commands::updater::{check_for_update, install_update}` to `handler()`.
- `apps/desktop/src-tauri/tests/commands.rs` — Keep Web↔Tauri command parity test green (note: coordinate with `apps/web/src/lib/client/tauri.ts` or add the two thin `invoke` wrappers in `tauri.ts` if needed so Task 001 ends with all tests passing!).

### Explicit Non-Goals

- Do **not** build the Svelte update banner or Settings UI yet (Task 002).
- Do **not** modify `.github/workflows/release.yml` yet (Task 003).

---

## Detailed Requirements

1. **`UpdateInfo` DTO (`commands/updater.rs`):**
   ```rust
   #[derive(Debug, Clone, Serialize)]
   pub struct UpdateInfo {
       pub available: bool,
       pub current_version: String,
       pub version: Option<String>,
       pub notes: Option<String>,
       pub pub_date: Option<String>,
       pub can_install_in_place: bool,
       pub release_url: Option<String>,
   }
   ```
   - `release_url`: when an update `v` is available, `Some(format!("https://github.com/Davidblkx/dsot/releases/tag/v{}", v.trim_start_matches('v')))`.
2. **Linux `.deb` Detection (`can_install_in_place()`):**
   - On `macos` and `windows`: `true`.
   - On `linux`: `std::env::var_os("APPIMAGE").is_some()` (testable via a pure helper `can_install_on(os: &str, has_appimage: bool) -> bool`!).
3. **Clean Shutdown Before Restart (`install_update`):**
   - Reject cleanly with an `InvalidInput` error if `!can_install_in_place()`.
   - Fetch the update via `app.updater()?.check().await`, download bytes (`update.download(|_, _| {}, || {}).await`), **close `DesktopState` (`state.close().await`)** so SQLite and the data directory lock are released, then call `update.install(&bytes)` and `app.restart()`.

---

## Acceptance Criteria

- [x] `tauri.conf.json` has `bundle.createUpdaterArtifacts = true`, the exact Minisign `pubkey`, and the GitHub Releases `latest.json` endpoint.
- [x] `commands/updater.rs` compiles cleanly with zero clippy warnings and unit tests cover `can_install_on` (Linux AppImage vs `.deb`, macOS, Windows) and `release_url` formatting.
- [x] `cargo clippy --locked --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings` and `cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml` pass cleanly.

---

## Verification

```bash
cargo clippy --locked --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
```
