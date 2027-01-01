# Task 006: Android Library Switcher (`Artists | Albums | Composers`), Discography Sections, Default Editions & Virtual Editions

- **Index:** [work/tasks/m16/index.md](./index.md)
- **Parent Plan:** [Plan 016](../../plans/016-milestone-16-album-first-library-model.md)
- **ADR:** [ADR 009: Album-First Library Model, Virtual Editions, and Composers](../../../docs/adr/009-album-first-library-model.md)
- **Depends On:** [Task 003](./003-cli-http-desktop-and-ffi-m16.md)

## Scope

### In Scope
1. **Repository & FFI wiring (`apps/android/app/src/main/java/pt/davidpires/dsot/data/`):**
   - Expose all M16 FFI methods on `DsotRepository` / `DsotBackend` and update `FakeDsotBackend.kt`:
     - `listAlbums()`, `updateReleaseGroup(...)`, `setAlbumComposers(...)`, `addAlbumContributor(...)`, `removeAlbumContributor(...)`
     - `listComposers()`, `composer(id)`, `createComposer(...)`, `updateComposer(...)`, `deleteComposer(...)`
     - `editionCandidates(releaseId)`, `previewVirtualEdition(...)`, `createVirtualEdition(...)`
2. **Library Switcher (`LibraryScreen.kt` & `LibraryViewModel.kt`):**
   - Top segmented/tab selector: **Artists | Albums | Composers** (persisted in preferences), all supporting List & adaptive Card Grid (`GridCells.Adaptive`).
   - **Albums tab:** Sortable by Year / Title / Recent; displays title, artist, year, and opens the album's default edition directly (or edition picker when >1 edition with no default).
   - **Composers tab:** Lists composers with album count + Add Composer dialog → `ComposerPane.kt` showing composed albums with performer & year.
   - Update Search results in Library to include matching Composers.
3. **Artist Detail (`ArtistPane.kt`) & Album/Edition Controls:**
   - Rename user-facing labels to **Album** / **Album release (Edition)**.
   - Group artist discography into **Albums** (by year), **Live Albums**, **EPs & Singles**, **Compilations & Soundtracks**, and **Appears On** (hiding empty sections).
   - On an album with >1 edition, show an **Editions (N)** switcher, **"Set as default"** action, **"Virtual edition"** badge when `derivedFromReleaseId != null`, and editable Album metadata (Year, Type, Composers).
   - Add **"Create edition from catalog"** dialog (`VirtualEditionDialog.kt`) listing oldest-first candidates, previewing auto-matched tracks with manual source-track override dropdowns, and creating the virtual edition with optional "Set as default".
4. **Android Auto (`DsotMediaTree.kt`):**
   - Prefer each album's `effectiveReleaseId` (default release) when browsing an artist's albums on Android Auto so cars play the user's preferred edition directly!

### Non-Goals
- Automatic MusicBrainz composer scraping.
- Playback queues / playlists.

## Acceptance Criteria & Edge Cases
- Android unit tests cover Library tab switching (Artists/Albums/Composers), Artist discography section grouping, Composer CRUD/linking, Virtual Edition preview/creation, and Android Auto default-edition resolution.
- `:app:testDebugUnitTest` and `:app:lintDebug` pass with zero errors.

## Verification Commands
```bash
cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug
```
