# Task 005: Android Media3 ExoPlayer, Android Auto Playback, PlayerBar & Docs

- **Index:** [work/tasks/m15/index.md](./index.md)
- **Parent Plan:** [Plan 015](../../plans/015-milestone-15-single-track-playback.md)
- **ADR:** [ADR 008: Audio Playback Architecture](../../../docs/adr/008-audio-playback.md)
- **Depends On:** [Task 003](./003-desktop-playback-commands-and-ffi.md)

## Scope

### In Scope
1. **Media3 ExoPlayer dependency (`apps/android/gradle/libs.versions.toml`, `apps/android/app/build.gradle.kts`):**
   - Add `media3-exoplayer = { module = "androidx.media3:media3-exoplayer", version.ref = "media3" }` and wire it into `app/build.gradle.kts`.
2. **Repository & FFI wiring (`apps/android/app/src/main/java/pt/davidpires/dsot/data/`):**
   - Expose `preparePlayback(assetId: String)` and `prepareRecordingPlayback(recordingId: String)` on `DsotRepository` / `DsotBackend` (and update `FakeDsotBackend.kt`).
   - Update Android models/call sites for `playableAssetId` on tracks & recordings.
3. **Real Media3 `ExoPlayer` inside `DsotMediaLibraryService` (`apps/android/app/src/main/java/pt/davidpires/dsot/auto/`):**
   - Add `ExoPlayback.kt` *(new)* implementing `PlaybackDelegate` (replacing `NoPlayback` in `DsotMediaLibraryService.kt`):
     - Configures `ExoPlayer` with `AudioAttributes` (`USAGE_MEDIA`, `CONTENT_TYPE_MUSIC`), `handleAudioFocus = true`, and `handleAudioBecomingNoisy = true`.
     - Resolves DSOT media items (e.g. `mediaId` `"asset:<id>"` or `"recording:<id>"` from `DsotMediaTree` or the phone UI) asynchronously via `DsotRepository.preparePlayback(...)` / `prepareRecordingPlayback(...)` (fetching remote files into cache on demand), attaches the local `file://` `Uri` and `MediaMetadata` (title, artist, album), and starts playback.
     - Surfaces clear errors if a track has no audio or cannot be fetched (offline peer).
     - Works seamlessly with background playback, system notification/lockscreen controls, Bluetooth/headset media buttons, and **Android Auto** single-track playback!
   - Update `DsotMediaTree.kt` so playable tracks in Android Auto are marked `isPlayable = true` with resolvable media IDs.
4. **Android Phone Player UI (`apps/android/app/src/main/java/pt/davidpires/dsot/ui/player/` *(new)*):**
   - `PlayerController.kt` (or `PlayerViewModel.kt`): connects to `DsotMediaLibraryService` via Media3 `MediaController`, exposes reactive `PlayerUiState` (idle/fetching/playing/paused/error, current title/artist, `positionMs`, `durationMs`), and actions `playAsset(assetId)`, `playRecording(recordingId)`, `togglePlayPause()`, `stop()`, `seekTo(positionMs)`.
   - `PlayerBar.kt`: persistent bottom bar in `DsotAppScaffold.kt` whenever a track is active/fetching (track title, artist, Play/Pause, Stop, Seek `Slider` with elapsed/duration, Fetching progress indicator, Error message).
   - Add Play buttons on Release tracks (`ArtistPane.kt` / release track rows) and Recording detail when `playableAssetId != null`.
5. **Documentation (`docs/`):**
   - Add `docs/guide/playback.md` (linked from `docs/SUMMARY.md`) explaining single-track playback across Desktop, CLI (`dsot play`), Web, and Android / Android Auto, plus remote on-demand fetching.
   - Update `docs/reference/cli.md` (`dsot play`), `docs/reference/http-api.md` (`GET /api/v1/files/{id}/stream` with Range support), and `docs/dev/building.md` (`libasound2-dev` + `pkg-config` on Linux).

### Non-Goals
- Playback queues, playlists, shuffle, repeat, or Next/Previous track skipping (Milestone 16).
- Unmetered/Wi-Fi-only remote fetch setting (future milestone).

## Acceptance Criteria & Edge Cases
- Android unit tests verify `ExoPlayback` / media ID resolution (asset vs. recording, offline fetch error), `PlayerController` state transitions (fetching → playing → paused → stopped, seek), and `DsotMediaTree` playable items.
- `:app:testDebugUnitTest` and `:app:lintDebug` pass with zero errors.
- All relative Markdown links across `docs/` resolve cleanly.

## Verification Commands
```bash
cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug
```
