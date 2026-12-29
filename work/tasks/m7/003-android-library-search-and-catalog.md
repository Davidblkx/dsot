# Task 003: Android Library, FTS5 Search & Catalog Import Screens

- **Milestone Index:** [work/tasks/m7/index.md](./index.md)
- **Parent Plan:** [Plan 007: Milestone 7](../../plans/007-milestone-7-android-and-ffi.md)
- **Depends On:** [Task 002](./002-android-scaffold-theme-and-foldable-chrome.md)

---

## Objective

Implement the native **Library & FTS5 Search** screen (with foldable `ListDetailPaneScaffold` on Z Fold unfolded screens) and the **Catalog Search & Import** screen (Deezer, MusicBrainz, Discogs) in `apps/android`.

---

## Files & Modules in Scope

- `apps/android/app/src/main/java/pt/davidpires/dsot/ui/library/LibraryViewModel.kt` & `LibraryScreen.kt` *(new)* — `ListDetailPaneScaffold`: Artists list + instant FTS5 search bar in list pane, Artist detail (aliases, release groups, releases, expandable tracklists, add/edit/delete dialogs) in detail pane.
- `apps/android/app/src/main/java/pt/davidpires/dsot/ui/catalog/CatalogViewModel.kt` & `CatalogScreen.kt` *(new)* — Provider filter chips (`All`, `Deezer`, `MusicBrainz`, `Discogs`), search form, candidate cards with provider/year/track-count badges, and one-click Import with Snackbar feedback.
- `apps/android/app/src/test/java/pt/davidpires/dsot/ui/` *(new)* — ViewModel unit tests using `FakeDsotBackend`.

### Explicit Non-Goals

- Do **not** implement Storage, Inbox, Devices, Settings, or Android Auto (Tasks 004–006).

---

## Detailed Requirements

1. **Foldable List-Detail (`LibraryScreen.kt`):**
   - Uses `SupportingPaneScaffold` / `ListDetailPaneScaffold` with `rememberListDetailPaneScaffoldNavigator<String>()` so:
     - On Z Fold cover screen (`Compact`): tapping an artist navigates cleanly to the detail pane with system back handling.
     - On Z Fold unfolded (`Expanded`): artists list stays visible on the left while the selected artist's releases and tracks render side-by-side on the right!
2. **FTS5 Search:**
   - Debounced query calling `DsotBackend.search(query)`, rendering grouped Artists, Release Groups, Releases, and Recordings.
3. **Catalog Search & Import:**
   - Calls `DsotBackend.catalogProviders()`, `catalogSearch(...)`, and `catalogImport(releaseRef)`, refreshing Library state upon import.

---

## Acceptance Criteria

- [ ] `LibraryViewModel` and `CatalogViewModel` unit tests pass against `FakeDsotBackend`.
- [ ] `LibraryScreen` uses `ListDetailPaneScaffold` with back navigation and state preservation across fold/unfold.
- [ ] `./gradlew :app:testDebugUnitTest` passes cleanly.

---

## Verification

```bash
cd apps/android && ./gradlew :app:testDebugUnitTest
```
