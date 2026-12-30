# Plan 011: Milestone 11 — Desktop Automatic Updates (Tauri v2 Updater)

- **Status:** Approved
- **Tasks:** [work/tasks/m11/index.md](../tasks/m11/index.md)
- **References:**
  - [ADR 007: Multi-Binary Architecture, HTTP REST API, and Auth](../../docs/adr/007-multi-binary-architecture-http-api-and-auth.md)
  - [docs/create-release.md](../../docs/create-release.md)

## Goal

Add signed, zero-server **automatic updates** to the **Desktop app (`apps/desktop`)** using `tauri-plugin-updater` + `tauri-plugin-process`, publishing a verified `latest.json` manifest on every GitHub Release (`https://github.com/Davidblkx/dsot/releases/latest/download/latest.json`) and surfacing a clean, non-intrusive update banner + Settings update control in `apps/web` (Desktop mode only).

### Definition of Done

1. **Tauri Updater & Process Plugins (`apps/desktop/src-tauri`):**
   - Add `tauri-plugin-updater = "2"` and `tauri-plugin-process = "2"` (and matching JS packages or thin Rust commands—keeping `apps/web` 100% transport-agnostic behind `DsotClient`!).
   - Configure `apps/desktop/src-tauri/tauri.conf.json`:
     - `bundle.createUpdaterArtifacts = true`
     - `plugins.updater.pubkey = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDFBRTk5RjA4NDZDOTREQjcKUldTM1RjbEdDSi9wR21BenpIaXE3OGRoTDlvY0pOT0NLNmhTZmZWTk5ZVXlqY1FQdFBRcEZiTncK"`
     - `plugins.updater.endpoints = ["https://github.com/Davidblkx/dsot/releases/latest/download/latest.json"]`
   - Expose clean Tauri commands (`check_for_update`, `install_update`) that:
     - Check `latest.json` and return `{ available, version, current_version, notes, pub_date, can_install_in_place, release_url }`.
     - Detect non-in-place Linux installs (e.g., `.deb` where `APPIMAGE` env var is absent on Linux) so the UI still notifies the user with a direct **"Download from GitHub"** link instead of failing!
     - On `install_update`: download & verify signature via `tauri-plugin-updater`, emit download progress events (or return cleanly), close `DesktopState` (`App` / SQLite / Iroh) cleanly, install, and relaunch via `app_handle.restart()`!
2. **In-App Desktop UX (`apps/web`):**
   - Strictly **Desktop-only** (`capabilities.supportsUpdates === true`; hidden in Web/Docker mode).
   - Silent non-blocking update check on app launch (can be toggled off via local preference in Settings → Updates / About, enabled by default).
   - Non-intrusive banner/pill in `AppShell.svelte` when an update is available (dismissible for the current version) with **Update & Restart** (when `can_install_in_place`) or **Download Release** (for Linux `.deb`, opening in system browser via `links.rs`).
   - **Settings → Updates** section showing current version, auto-check toggle, manual **"Check for updates"** button, release notes preview, progress/installing state, and clear error reporting.
3. **Signed Updater Artifacts & `latest.json` in `.github/workflows/release.yml`:**
   - **Requires** `TAURI_SIGNING_PRIVATE_KEY` (and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` if set—fails fast with a clear error pointing to `docs/create-release.md` if `TAURI_SIGNING_PRIVATE_KEY` is missing!).
   - Each desktop matrix job uploads its signed updater bundle + `.sig` to the release (Linux `.AppImage` + `.sig`, macOS `aarch64` `.app.tar.gz` + `.sig`, Windows `x86_64` `-setup.exe` + `.sig`) and passes platform metadata + signature as a workflow artifact.
   - A final **`publish-updater-manifest`** job (`needs: desktop`) assembles a valid Tauri v2 `latest.json` (`version`, `notes`, `pub_date`, `platforms`: `linux-x86_64`, `darwin-aarch64`, `windows-x86_64`) and attaches `latest.json` to the GitHub Release via `gh release upload --clobber`.
4. **Docs Updated:**
   - `docs/create-release.md`: Document `TAURI_SIGNING_PRIVATE_KEY` / `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` one-time setup (and backup warning) + `latest.json` verification.
   - `docs/devices/desktop.md`: Document automatic updates (macOS, Windows, Linux `.AppImage`) and `.deb` notification fallback.

### Explicit Non-Goals

- Android in-app self-updater (Android updates via Obtainium / GitHub Releases signed APK).
- Custom update server or staged rollouts (GitHub Releases `latest.json` is sufficient and zero-maintenance).
- Auto-updating `.deb` packages via `apt` repository.

---

## Phase 1: Tauri Updater Backend & `tauri.conf.json` (`apps/desktop`)

**Modules:** `apps/desktop/src-tauri/Cargo.toml`, `tauri.conf.json`, `capabilities/default.json`, `src/lib.rs`, `src/commands/updater.rs` *(new)*, `src/commands/mod.rs`

- Add `tauri-plugin-updater = "2"` and `tauri-plugin-process = "2"` to `apps/desktop/src-tauri/Cargo.toml` (refresh `apps/desktop/src-tauri/Cargo.lock`).
- Update `tauri.conf.json`:
  - `bundle.createUpdaterArtifacts = true`
  - `plugins.updater`: `pubkey` + `endpoints: ["https://github.com/Davidblkx/dsot/releases/latest/download/latest.json"]`
- Implement `commands/updater.rs`:
  - `UpdateInfo` DTO: `available: bool`, `current_version: String`, `version: Option<String>`, `notes: Option<String>`, `pub_date: Option<String>`, `can_install_in_place: bool`, `release_url: Option<String>`.
  - `can_install_in_place()` helper: `true` on macOS and Windows; on Linux, `true` iff `std::env::var_os("APPIMAGE").is_some()` (otherwise `false` for `.deb` / manual installs so UI shows a GitHub Release link instead of attempting an unsupported AppImage swap!).
  - `check_for_update(app: AppHandle)`: calls `app.updater()?.check().await`, maps to `UpdateInfo` (never fails startup if offline—returns clear error on manual check, silently ignored on background startup check).
  - `install_update(app: AppHandle, state: State<'_, DesktopState>)`:
    1. Rejects cleanly if `!can_install_in_place()`.
    2. Checks/fetches update via `app.updater()?.check().await`, downloads & verifies signature (`download_and_install` or `download` → `state.close().await` → `install` → `app.restart()`).
    3. Crucial order: **close `DesktopState` (`state.close().await`) right before `install` + `app.restart()`** so SQLite WAL and `data_dir` lock are released cleanly before the new process starts!

---

## Phase 2: Desktop-Only Update UI (`apps/web`)

**Modules:** `apps/web/src/lib/client/{types,index,http,tauri}.ts`, `apps/web/src/lib/stores/updater.svelte.ts` *(new)*, `apps/web/src/components/UpdateBanner.svelte` *(new)*, `apps/web/src/components/settings/Updates.svelte` *(new)*, `apps/web/src/components/AppShell.svelte`, `apps/web/src/routes/SettingsView.svelte`

- Extend `ClientCapabilities` with `supportsUpdates: boolean` (`true` in `TauriDsotClient`, `false` in `HttpDsotClient`).
- Add `checkForUpdate(): Promise<UpdateInfo>` and `installUpdate(): Promise<void>` to `DsotClient` (`TauriDsotClient` invokes `check_for_update` / `install_update`; `HttpDsotClient` is a no-op/unsupported).
- `updater.svelte.ts`:
  - Persists `dsot.autoCheckUpdates` (`true` by default) and `dsot.dismissedUpdateVersion` in `localStorage`.
  - Runs a silent non-blocking check once on Desktop startup when `autoCheckUpdates` is enabled (swallowing offline/network errors silently).
- `UpdateBanner.svelte`:
  - Shown at top of `AppShell` when an undismissed update is available: `"DSOT vX.Y.Z is available"` + **Update & Restart** (or **Download** link for `.deb`) + dismiss `×`.
- `Settings → Updates` (`Updates.svelte`):
  - Shows current version, auto-check toggle, **Check for updates** button, status ("Up to date" / "vX.Y.Z available" + notes), **Install & Restart** / **Download**, and inline error display on manual check failure.
- Vitest tests in `apps/web/tests/updater.test.ts` covering: hidden in Web mode, startup check + banner, dismiss persistence, in-place install vs `.deb` download fallback, and manual check error handling.

---

## Phase 3: Release Workflow `latest.json` Generation & Docs

**Files:** `.github/workflows/release.yml`, `scripts/build-updater-manifest.sh` *(new)*, `docs/create-release.md`, `docs/devices/desktop.md`

- In `.github/workflows/release.yml`:
  - **`desktop` job:**
    - Fails fast if `TAURI_SIGNING_PRIVATE_KEY` is missing (pointing to `docs/create-release.md`).
    - Passes `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` to `npm --prefix apps/desktop run build`.
    - Collects & uploads the updater bundle + `.sig` alongside the regular installers:
      - Linux: `dsot-desktop-$TAG-linux-x86_64.AppImage` + `.AppImage.sig` (already uploaded as `.AppImage`; add `.sig` + manifest fragment)
      - macOS: `dsot-desktop-$TAG-macos-aarch64.app.tar.gz` + `.app.tar.gz.sig`
      - Windows: `dsot-desktop-$TAG-windows-x86_64-setup.exe` + `-setup.exe.sig`
    - Uploads a tiny JSON fragment artifact per platform (`updater-<platform>.json` containing `platform`, `url`, `signature`).
  - **`publish-updater-manifest` job (`needs: [verify-version, desktop]`):**
    - Downloads the 3 platform fragments, reads the GitHub Release body (`gh release view "$TAG" --json body,publishedAt`), builds `latest.json` via `scripts/build-updater-manifest.sh` (testable locally!), validates JSON, and uploads `latest.json` to the release via `gh release upload "$TAG" latest.json --clobber`.
- Update `docs/create-release.md` (add Tauri signing key setup + `latest.json` in Release Matrix) and `docs/devices/desktop.md` (explain automatic updates + `.deb` fallback).

---

## Verification Matrix

1. **Desktop Rust (`apps/desktop/src-tauri`):** `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked` (including `the_interface_and_the_app_have_the_same_commands` parity test and `can_install_in_place` unit tests).
2. **Web/Desktop UI (`apps/web`):** `npm run check`, `npm run test` (new `updater.test.ts`), and `npm run build`.
3. **Manifest Script:** Offline unit test running `scripts/build-updater-manifest.sh` against sample platform fragments and asserting valid Tauri v2 `latest.json` schema (`version`, `notes`, `pub_date`, `platforms.{linux-x86_64,darwin-aarch64,windows-x86_64}.{url,signature}`).
4. **Workspace & Docs:** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, and docs Markdown link check.

---

## Proposed Task Breakdown (`work/tasks/m11/` — After Plan Approval)

1. `001-tauri-updater-plugin-and-commands.md` — `tauri-plugin-updater` + `tauri-plugin-process`, `tauri.conf.json` pubkey/endpoints, `commands/updater.rs` (including `.deb` detection & clean `DesktopState::close()` before restart), and unit tests.
2. `002-desktop-update-ui-and-settings.md` — `DsotClient` update methods, `updater.svelte.ts`, `UpdateBanner.svelte`, `Settings → Updates`, and Vitest tests.
3. `003-release-updater-manifest-and-docs.md` — `scripts/build-updater-manifest.sh`, `.github/workflows/release.yml` signing check + `.sig` uploads + `publish-updater-manifest` (`latest.json`), and `docs/{create-release,devices/desktop}.md` updates.
