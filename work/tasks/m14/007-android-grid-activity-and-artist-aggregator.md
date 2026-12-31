# Task 007: Android Library Card Grid, Activity Sheet, Artist Aggregator & Update Check

- **Index:** [work/tasks/m14/index.md](./index.md)
- **Parent Plan:** [Plan 014](../../plans/014-milestone-14-artist-aggregator-library-polish.md)
- **Depends On:** [Task 004](./004-cli-http-desktop-and-ffi-m14.md)

## Scope

### In Scope
1. **Repository & FFI wiring (`apps/android/app/src/main/java/pt/davidpires/dsot/data/`):**
   - Expose new FFI methods on `DsotRepository` / `DsotBackend` (and update `FakeDsotBackend.kt`):
     - `duplicateArtistGroups()`, `mergeArtists(...)`, `searchCatalogArtists(...)`, `lookupCatalogArtist(...)`, `enrichArtist(...)`
     - `tasks()`, `cancelTask(id)`, `clearFinishedTasks()`
   - Update artist list mapping to carry `releaseCount`.
2. **Library Card/Grid View ([#3](https://github.com/Davidblkx/dsot/issues/3)):**
   - In `apps/android/app/src/main/java/pt/davidpires/dsot/ui/library/LibraryScreen.kt` & `LibraryViewModel.kt`:
     - Add a **List / Grid** toggle button persisted in `SharedPreferences` (defaulting to List).
     - Grid mode uses `LazyVerticalGrid(columns = GridCells.Adaptive(160.dp))` rendering compact artist cards showing **name** and **release count** (`3 releases`) — adapts smoothly on phones and unfolded Z Fold / tablets.
3. **Header Activity / Tasks Bottom Sheet:**
   - Add a top-bar icon button (with a live running-count badge) in `Screen` / app shell opening a `ModalBottomSheet` (`ActivitySheet.kt` + `ActivityViewModel.kt`).
   - Polls `tasks()` while running tasks exist or while the sheet is open; displays `LinearProgressIndicator` (determinate when `total != null`, indeterminate otherwise), `completed / total`, `detail`, `bytesTransferred`, **Cancel** button for cancellable running tasks, and **Clear finished** for recent history.
4. **Artist Aggregator — Merge & Enrich ([#4](https://github.com/Davidblkx/dsot/issues/4)):**
   - Add **"Merge & enrich"** entry from `LibraryScreen.kt` (opening a dedicated dialog/sheet/screen) and **"Enrich from catalog"** action in `ArtistPane.kt`.
   - **Merge:** Shows suggested duplicate groups + manual multi-select of any 2+ artists, primary artist radio selector, alias/release preview, and Confirm button.
   - **Enrich:** Catalog search → pick match → field-by-field checkboxes (empty fields pre-checked, existing fields unchecked) → Apply.
5. **Android Update Check in Settings:**
   - Add an `UpdateChecker` (`apps/android/app/src/main/java/pt/davidpires/dsot/data/UpdateChecker.kt`) with clean SemVer comparison and `latest.json` parsing (`https://github.com/Davidblkx/dsot/releases/latest/download/latest.json`, injectable HTTP fetcher for offline unit tests).
   - Add an **Updates** section in Settings (`SettingsSections.kt` + `SettingsViewModel.kt`) alongside the existing version display:
     - Shows current `BuildConfig.VERSION_NAME`.
     - **"Check for updates"** button → shows "Up to date" or "Update available: vX.Y.Z" (+ release notes preview) + **"Open GitHub release"** button (`Intent.ACTION_VIEW` to `https://github.com/Davidblkx/dsot/releases/tag/v<version>`).

### Non-Goals
- In-app APK self-downloading/installing (opening the GitHub release page in the browser is intentional and avoids `REQUEST_INSTALL_PACKAGES` permission).

## Acceptance Criteria & Edge Cases
- Library List / Grid toggle persists across ViewModel restarts and works alongside search filtering and Z Fold two-pane selection.
- Activity sheet updates live, cancels running tasks cleanly, and clears finished history.
- Artist merge & enrichment flows handle errors gracefully and refresh the library list + selected artist pane after completion.
- `UpdateChecker` unit tests verify SemVer comparisons (`0.5.0 < 0.6.0`, `0.5.0 == 0.5.0`, `0.10.0 > 0.9.0`, `v`-prefixed versions), `latest.json` parsing, network error handling, and release URL construction.
- `:app:testDebugUnitTest` and `:app:lintDebug` pass with zero errors.

## Verification Commands
```bash
cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug
```
