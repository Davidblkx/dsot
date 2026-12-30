# Task 006: Android Network Sync, Dangling Files, App Version UI & Docs/Bug Closure

- **Milestone Index:** [work/tasks/m12/index.md](./index.md)
- **Parent Plan:** [Plan 012: Milestone 12](../../plans/012-milestone-12-network-sync-and-dangling-files.md)
- **Depends On:** [Task 004](./004-http-desktop-and-ffi-sync-and-dangling.md)

---

## Objective

Complete Milestone 12 on **Android (`apps/android`)** (replace-on-join confirmation dialog, foreground-only auto-sync lifecycle, Settings → Network auto-sync controls, Settings → Storage dangling-files check & delete, and **app version display on the Settings screen**), mark [work/bugs/sync.md](../../bugs/sync.md) as resolved, and update user/reference documentation.

---

## Files & Modules in Scope

- `apps/android/app/src/main/java/pt/davidpires/dsot/data/{DsotBackend,DsotRepository,Config}.kt` — Wire `pairDevice(ticket, replace)`, `findDanglingFiles`, `deleteDanglingFiles`, `coreVersion`, and `network.auto_sync_*` config fields.
- `apps/android/app/src/main/java/pt/davidpires/dsot/ui/devices/{DevicesViewModel,DevicesScreen}.kt` — Network-first Devices UI with **Sync Network** button and replace-on-join confirmation dialog when `LibraryNotEmpty` is returned (stating audio files on disk will not be deleted).
- `apps/android/app/src/main/java/pt/davidpires/dsot/ui/settings/{SettingsViewModel,SettingsScreen,SettingsSections,ConfigPatchBuilder}.kt` —
  - Add auto-sync controls under **Network** (`auto_sync_on_start`, `auto_sync_interval_secs`, `auto_sync_debounce_secs`), noting that on Android auto-sync runs only while the app is open.
  - Add **"Check for dangling files"** action under **Storage** with file list, total size, and confirmation dialog before deleting.
  - Display **App version** (`DSOT v<versionName> (build <versionCode>)`, `core v<coreVersion>`) cleanly on the Settings screen (enable `buildConfig = true` or read from `PackageManager`—keep unit tests JVM/Robolectric-friendly!).
- `apps/android/app/src/test/java/pt/davidpires/dsot/` — Update `FakeDsotBackend.kt`, `DevicesViewModelTest.kt`, `SettingsViewModelTest.kt`, and `ConfigPatchBuilderTest.kt`.
- `work/bugs/sync.md` — Update status from `Open` to `Resolved` (referencing Plan 012 / Milestone 12).
- `docs/guide/{sync,storage}.md` & `docs/reference/{cli,configuration,http-api}.md` — Document replace-on-join (`--replace`), automatic sync settings (`auto_sync_on_start`, `auto_sync_interval_secs`, `auto_sync_debounce_secs`), and dangling physical files cleanup (`dsot file dangling`, `/api/v1/storage/dangling*`).

### Explicit Non-Goals

- Do **not** add Android `WorkManager` or background sync services while the app is closed.

---

## Acceptance Criteria

- [x] Android `DevicesViewModelTest`, `SettingsViewModelTest`, and `ConfigPatchBuilderTest` cover replace-on-join confirmation, auto-sync settings, dangling-files check & delete, and app version display.
- [x] `cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug` passes cleanly.
- [x] `work/bugs/sync.md` is marked `Resolved` and `docs/` pages have zero broken Markdown links.
- [x] Full workspace checks (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`) pass cleanly.

---

## Verification

```bash
cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
