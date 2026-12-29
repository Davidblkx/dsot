# Task 006: Android Auto Foundation (`MediaLibraryService`)

- **Milestone Index:** [work/tasks/m7/index.md](./index.md)
- **Parent Plan:** [Plan 007: Milestone 7](../../plans/007-milestone-7-android-and-ffi.md)
- **Depends On:** [Task 003](./003-android-library-search-and-catalog.md)

---

## Objective

Implement the native **Android Auto** foundation in `apps/android` using Jetpack Media3 `MediaLibraryService` backed directly by `DsotRepository` (`DsotApp`), enabling car head units to browse **Artists**, **Albums (Releases)**, **Tracks**, and run **FTS5 Search** over the local DSOT library, with a clean `PlaybackDelegate` seam ready for the Playback milestone.

---

## Files & Modules in Scope

- `apps/android/app/build.gradle.kts` & `gradle/libs.versions.toml` — Add `androidx.media3:media3-session` and `androidx.media3:media3-common`.
- `apps/android/app/src/main/res/xml/automotive_app_desc.xml` *(new)* — `<automotiveApp><uses name="media"/></automotiveApp>`.
- `apps/android/app/src/main/AndroidManifest.xml` — Declare `DsotMediaLibraryService` with `androidx.media3.session.MediaLibraryService` intent filter and `com.google.android.gms.car.application` metadata.
- `apps/android/app/src/main/java/pt/davidpires/dsot/auto/DsotMediaTree.kt` *(new)* — Pure Kotlin browse & search tree builder (`root` → `artists` / `albums`, `artist:<id>` → releases, `release:<id>` → playable track `MediaItem`s, plus FTS5 `search(query)`).
- `apps/android/app/src/main/java/pt/davidpires/dsot/auto/DsotMediaLibraryService.kt` *(new)* — Media3 `MediaLibraryService` wiring `DsotMediaTree` into `MediaLibrarySession.Callback` (`onGetLibraryRoot`, `onGetChildren`, `onGetItem`, `onSearch`, `onGetSearchResult`) and a minimal placeholder `Player` / `PlaybackDelegate` seam for the upcoming Playback milestone.
- `apps/android/app/src/test/java/pt/davidpires/dsot/auto/DsotMediaTreeTest.kt` *(new)* — JVM unit tests verifying root nodes, artist/album/track browse hierarchy, pagination, and FTS5 search mapping.
- `README.md` — Add a concise "Android & Android Auto (DHU)" testing note under apps documentation once M7 is implemented.

### Explicit Non-Goals

- Do **not** implement actual audio decoding or `ExoPlayer` playback yet (that belongs to the Playback milestone; `DsotMediaLibraryService` uses a clean `ForwardingSimpleBasePlayer` / `PlaybackDelegate` stub so playback drops in cleanly later!).

---

## Detailed Requirements

1. **Android Auto Browse Hierarchy (`DsotMediaTree.kt`):**
   - `"root"` → browsable root item (`isBrowsable = true, isPlayable = false`).
   - Children of `"root"`:
     - `"artists"` (title: `"Artists"`, `MEDIA_TYPE_FOLDER_ARTISTS`)
     - `"albums"` (title: `"Albums"`, `MEDIA_TYPE_FOLDER_ALBUMS`)
   - Children of `"artists"` → `"artist:<entity_id>"` (`MEDIA_TYPE_ARTIST`, browsable).
   - Children of `"artist:<entity_id>"` → `"release:<entity_id>"` (`MEDIA_TYPE_ALBUM`, browsable, with artist & year metadata).
   - Children of `"albums"` → `"release:<entity_id>"` (`MEDIA_TYPE_ALBUM`, browsable).
   - Children of `"release:<entity_id>"` → `"track:<entity_id>"` (`MEDIA_TYPE_MUSIC`, playable, with title, artist, album, track number, and duration metadata).
   - Respect Media3 `page` and `pageSize` slicing cleanly (no out-of-bounds crashes!).
2. **Android Auto Search:**
   - `onSearch` calls `DsotRepository.search(query)` (FTS5) off the main thread, notifies `session.notifySearchResultChanged(browser, query, count, params)`, and `onGetSearchResult` returns the matching `MediaItem`s.

---

## Acceptance Criteria

- [ ] `DsotMediaTreeTest` verifies `root`, `artists`, `albums`, `artist:<id>`, `release:<id>`, pagination bounds, and `search(query)` against `FakeDsotBackend`.
- [ ] `AndroidManifest.xml` and `automotive_app_desc.xml` properly register `DsotMediaLibraryService` for Android Auto.
- [ ] `./gradlew :app:testDebugUnitTest` passes cleanly.

---

## Verification

```bash
cd apps/android && ./gradlew :app:testDebugUnitTest
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```
