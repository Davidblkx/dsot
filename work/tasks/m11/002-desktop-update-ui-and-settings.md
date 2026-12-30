# Task 002: Desktop Update Banner & Settings UI (`apps/web`)

- **Milestone Index:** [work/tasks/m11/index.md](./index.md)
- **Parent Plan:** [Plan 011: Milestone 11](../../plans/011-milestone-11-desktop-auto-updates.md)
- **Depends On:** [Task 001](./001-tauri-updater-plugin-and-commands.md)

---

## Objective

Add Desktop-only automatic update checking, a dismissible `UpdateBanner.svelte` in `AppShell`, and a **Settings → Updates** panel in `apps/web` backed by `DsotClient` (`TauriDsotClient` invoking `check_for_update` / `install_update`; hidden in Web/Docker mode).

---

## Files & Modules in Scope

- `apps/web/src/lib/client/{types,index,http,tauri}.ts` — Add `UpdateInfo`, `supportsUpdates: boolean` on `ClientCapabilities` (`true` on Desktop, `false` on HTTP/Web), `checkForUpdate()`, and `installUpdate()`.
- `apps/web/src/lib/stores/updater.svelte.ts` *(new)* — Reactive updater store:
  - `autoCheck: boolean` (persisted in `localStorage`, default `true`)
  - `dismissedVersion: string | null` (persisted in `localStorage`)
  - `checking`, `installing`, `update: UpdateInfo | null`, `error: string | null`
  - `checkOnStartup()` (silent, swallows offline/network errors, no-op when `!supportsUpdates` or `!autoCheck`)
  - `checkNow()` (manual check, surfaces errors clearly)
  - `install()` (calls `client.installUpdate()`, surfaces errors clearly)
  - `dismiss()` (hides banner for `update.version`)
- `apps/web/src/components/UpdateBanner.svelte` *(new)* & `apps/web/src/components/AppShell.svelte` — Non-intrusive top banner when an undismissed update is available, showing version, **Update & Restart** (when `can_install_in_place`) or **Download** link (`target="_blank" rel="noopener noreferrer"`, opening in system browser on Desktop via `links.rs`), and dismiss button.
- `apps/web/src/components/settings/Updates.svelte` *(new)* & `apps/web/src/routes/SettingsView.svelte` — Desktop-only Updates section/tab showing current version, auto-check toggle, **Check for updates** button, status ("Up to date" / "vX.Y.Z available" + release notes), **Install & Restart** / **Download**, and inline error banner.
- `apps/web/tests/updater.test.ts` *(new)* & `apps/web/tests/fakes.ts` — Vitest tests for all updater flows.

### Explicit Non-Goals

- Do **not** show update banners or Settings → Updates in Web/Docker mode (`capabilities.supportsUpdates === false`).
- Do **not** modify `.github/workflows/release.yml` (Task 003).

---

## Detailed Requirements

1. **Silent Startup Check:**
   - Triggered once when `AppShell` mounts in Desktop mode (`capabilities.supportsUpdates && updater.autoCheck`).
   - Network/offline errors during background startup checks must be ignored silently (never flash an error banner when offline!).
2. **In-Place vs. Manual Fallback (`.deb`):**
   - When `update.can_install_in_place === true`: render **Update & Restart** button (disabled with busy indicator while installing).
   - When `update.can_install_in_place === false`: render **Download from GitHub** link pointing to `update.release_url` with a short note (e.g. *"Installed via package manager — download the new package from GitHub"*).
3. **Web↔Tauri Command Parity:**
   - Ensure `apps/web/src/lib/client/tauri.ts` calls `check_for_update` and `install_update` matching `apps/desktop/src-tauri/src/lib.rs` so `the_interface_and_the_app_have_the_same_commands` passes!

---

## Acceptance Criteria

- [x] `updater.test.ts` covers: hidden in Web mode, silent startup check + banner display, offline startup check stays quiet, dismiss hides banner for that version, in-place install invokes `installUpdate`, `.deb` fallback shows download link instead of install button, and manual check errors render clearly.
- [x] `npm --prefix apps/web run check`, `npm --prefix apps/web run test`, `npm --prefix apps/web run build`, and `cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml` all pass cleanly.

---

## Verification

```bash
npm --prefix apps/web run check
npm --prefix apps/web run test
npm --prefix apps/web run build
cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
```
