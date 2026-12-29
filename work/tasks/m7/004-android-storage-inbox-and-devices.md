# Task 004: Android Storage, Inbox & Devices/Sync Screens

- **Milestone Index:** [work/tasks/m7/index.md](./index.md)
- **Parent Plan:** [Plan 007: Milestone 7](../../plans/007-milestone-7-android-and-ffi.md)
- **Depends On:** [Task 002](./002-android-scaffold-theme-and-foldable-chrome.md)

---

## Objective

Implement the native **Storage & Folder Import**, **Inbox Triage**, and **Devices & P2P Sync** screens in `apps/android`, using foldable-friendly `ListDetailPaneScaffold` layouts where appropriate.

---

## Files & Modules in Scope

- `apps/android/app/src/main/java/pt/davidpires/dsot/ui/storage/StorageViewModel.kt` & `StorageScreen.kt` *(new)* — Volume health/priority/mode dashboard, Scan button, Organize modal (dry-run preview before apply), Import Folder action (app-managed Music directory + SAF `OpenDocumentTree` helper), and Blob Cache stats + Prune.
- `apps/android/app/src/main/java/pt/davidpires/dsot/ui/inbox/InboxViewModel.kt` & `InboxScreen.kt` *(new)* — Pending/Resolved/Failed filter tabs, quick-capture FAB, M4 suggested releases list, and Resolve / Fail / Reopen / Delete actions (List-Detail on unfolded Z Fold).
- `apps/android/app/src/main/java/pt/davidpires/dsot/ui/devices/DevicesViewModel.kt` & `DevicesScreen.kt` *(new)* — Local device card (`name`, `endpoint_id`), Start/Stop P2P networking toggle, Generate Pairing Ticket (copy & Android Share Sheet), Pair Device (paste ticket), paired devices list with unpair, and Sync Now with result summary.
- `apps/android/app/src/test/java/pt/davidpires/dsot/ui/` *(new)* — Unit tests for `StorageViewModel`, `InboxViewModel`, and `DevicesViewModel`.

### Explicit Non-Goals

- Do **not** implement Settings/Logging or Android Auto (Tasks 005–006).

---

## Detailed Requirements

1. **Storage Safety:**
   - Organize always previews `dry_run = true` before enabling **Apply**.
   - Clearly handles Android scoped storage by defaulting local music storage to `context.getExternalFilesDir(Environment.DIRECTORY_MUSIC)` and explaining permissions when importing external folders.
2. **Inbox Triage:**
   - Surfaces Milestone 4 suggested releases (`provider:id`) with one-tap resolution.
3. **Devices & Sync:**
   - Pairing tickets can be copied to clipboard or shared via Android `Intent.ACTION_SEND`.
   - Sync Now runs off the main thread (`Dispatchers.IO`) and surfaces exact cell/blob sync stats or clear error messages.

---

## Acceptance Criteria

- [ ] `StorageViewModel`, `InboxViewModel`, and `DevicesViewModel` unit tests pass against `FakeDsotBackend`.
- [ ] All three screens wire cleanly into `DsotAppScaffold` navigation destinations.
- [ ] `./gradlew :app:testDebugUnitTest` passes cleanly.

---

## Verification

```bash
cd apps/android && ./gradlew :app:testDebugUnitTest
```
