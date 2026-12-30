# Task 005: Web & Desktop Network-First Sync, Dangling Files & App Version UI (`apps/web`)

- **Milestone Index:** [work/tasks/m12/index.md](./index.md)
- **Parent Plan:** [Plan 012: Milestone 12](../../plans/012-milestone-12-network-sync-and-dangling-files.md)
- **Depends On:** [Task 004](./004-http-desktop-and-ffi-sync-and-dangling.md)

---

## Objective

Update `apps/web` (powering both Web and Tauri Desktop) with:
1. **Network-first Devices UI** (`DevicesView.svelte`) with **Sync Network** and a **Replace-on-Join confirmation modal** when pairing a non-empty device.
2. **Settings → Network** controls for auto-sync (`auto_sync_on_start`, `auto_sync_interval_secs` in minutes, `auto_sync_debounce_secs`).
3. **Settings → Storage** **"Check for dangling files"** panel with preview list, total size, and explicit **"Delete dangling files"** confirmation.
4. **App version (`vX.Y.Z`)** displayed cleanly in the left sidebar footer (`AppShell.svelte`).

---

## Files & Modules in Scope

- `apps/web/src/lib/client/{types,index,http,tauri}.ts` — Update `pairDevice(ticket, replace?)`, add `findDanglingFiles(volume?)`, `deleteDanglingFiles(files)`, and preserve `details` on `ApiClientError` for `library_not_empty`.
- `apps/web/src/lib/config/patch.ts` — Support `network.auto_sync_on_start`, `network.auto_sync_interval_secs`, and `network.auto_sync_debounce_secs`.
- `apps/web/src/routes/DevicesView.svelte` — Frame as **Your DSOT Network** with primary **Sync Network** button; when `pairDevice(ticket, false)` fails with `code === "library_not_empty"`, open a clear confirmation modal showing local counts (*"Replace this device's local catalog? Your audio files on disk will not be deleted."*) and retry `pairDevice(ticket, true)` on confirm.
- `apps/web/src/components/settings/Network.svelte` — Add auto-sync controls (toggle for startup sync, interval in minutes [default 15, 0 = off], debounce seconds [default 10, 0 = off]).
- `apps/web/src/components/settings/Volumes.svelte` (or new `DanglingFiles.svelte` inside `SettingsView.svelte` / `StorageView.svelte`) — Add **"Check for dangling files"** tool listing unreferenced audio files in managed local volumes, total reclaimable size, and an explicit confirmation dialog before deleting.
- `apps/web/src/components/AppShell.svelte` — Display `v<version>` (from `health().cli_version` or `core_version` / package version) cleanly in the left sidebar footer.
- `apps/web/tests/` — Extend `storage-devices.test.ts`, `settings.test.ts`, `patch.test.ts`, and `fakes.ts` with Vitest tests covering replace-on-join confirmation, auto-sync settings patch, dangling-files check & delete, and sidebar version display.

### Explicit Non-Goals

- Do **not** auto-delete dangling files without showing the list and requiring explicit confirmation.

---

## Acceptance Criteria

- [x] `DevicesView` prompts with counts and retries with `replace: true` on `library_not_empty` without losing the entered ticket.
- [x] `Settings → Network` edits all three auto-sync fields cleanly via `ConfigPatch`.
- [x] `Settings → Storage` checks for dangling files, displays paths & total size (or "No dangling files found"), and deletes only after explicit confirmation.
- [x] Left sidebar footer displays the app version (`vX.Y.Z`) cleanly in both Web and Desktop modes.
- [x] `npm --prefix apps/web run check`, `npm --prefix apps/web run test`, `npm --prefix apps/web run build`, and `cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml` all pass cleanly.

---

## Verification

```bash
npm --prefix apps/web run check
npm --prefix apps/web run test
npm --prefix apps/web run build
cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
```
