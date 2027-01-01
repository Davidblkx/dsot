# Task 006: Android Queues, Playlists, Auto-Advance Playback & Android Auto (`apps/android`)

- **Index:** [work/tasks/m17/index.md](./index.md)
- **Parent Plan:** [Plan 017](../../plans/017-milestone-17-queues-and-playlists.md)
- **ADR:** [ADR 010: First-Party Persistent Queues, Playlists, and Fast Queue Sync](../../../docs/adr/010-queues-and-playlists.md)
- **Depends On:** [Task 003](./003-cli-http-desktop-and-ffi-m17.md)

## Scope

### In Scope
1. **Repository & FFI wiring (`apps/android/app/src/main/java/pt/davidpires/dsot/data/`):**
   - Expose all M17 playlist & queue methods on `DsotRepository` / `DsotBackend` and update `FakeDsotBackend.kt`.
2. **Auto-Advance & Media3 `ExoPlayer` (`apps/android/app/src/main/java/pt/davidpires/dsot/auto/` & `ui/player/`):**
   - Wire `ExoPlayback` / `DsotMediaLibraryService` / `PlayerController` so:
     - Natural track end (`Player.STATE_ENDED`) advances automatically via `repository.nextQueueItem(...)` (honoring `Off`, `Queue`, `Track` loop modes).
     - Hardware / notification / lockscreen / Bluetooth / Android Auto **Next** and **Previous** buttons call `nextQueueItem` / `previousQueueItem`.
     - Starting playback of a track, album, or playlist creates/updates the persistent `Queue` and plays its active item.
     - Live-reloads active queue updates when synced from another device.
3. **Android UI:**
   - **Upgraded `PlayerBar.kt`:** Add **Previous**, **Play/Pause**, **Next**, **Loop** toggle, **Stop**, and tap to open the **Queues** view/sheet.
   - **Queues & Playlists UI:**
     - **Queues** view/sheet: Active Queue (reorder, remove, click to jump, **Shuffle** destructive, **Loop**, **Sync to playlist**, **Save as playlist**) + Saved Queues History across devices with **Resume** and **Delete**.
     - **Playlists** screen (reachable from Library switcher or navigation): create, rename, duplicate, delete, reorder/remove tracks, Play playlist.
     - **Play album**, **Play next**, **Add to queue**, and **Add to playlist** actions on Albums & Tracks.
     - **Settings → Playback:** `queue_prune_min_duration_secs` (minutes), `queue_prune_min_tracks`, and `queue_max_saved` in `SettingsSections.kt` + `ConfigPatchBuilder`.
4. **Android Auto (`DsotMediaTree.kt`):**
   - Add **Playlists** and **Queues** folders to the root Android Auto browse tree so drivers can resume a saved queue or play a playlist directly from the car!

### Non-Goals
- Progressive audio streaming (Milestone 18).
- Mid-track resume position across devices.

## Acceptance Criteria & Edge Cases
- Android unit tests cover queue auto-advance (`Off`, `Queue`, `Track` loop), Next/Previous, destructive Shuffle, Sync to playlist, Save as playlist, Playlist CRUD, Settings → Playback patch building, and Android Auto Playlists/Queues browse tree.
- `:app:testDebugUnitTest` and `:app:lintDebug` pass with zero errors.

## Verification Commands
```bash
cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug
```
