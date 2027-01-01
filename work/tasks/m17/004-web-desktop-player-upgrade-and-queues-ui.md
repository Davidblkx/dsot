# Task 004: Web & Desktop Player Upgrade (Auto-Advance/Next/Prev/Loop), Queues View & Playback Settings (`apps/web`)

- **Index:** [work/tasks/m17/index.md](./index.md)
- **Parent Plan:** [Plan 017](../../plans/017-milestone-17-queues-and-playlists.md)
- **ADR:** [ADR 010: First-Party Persistent Queues, Playlists, and Fast Queue Sync](../../../docs/adr/010-queues-and-playlists.md)
- **Depends On:** [Task 003](./003-cli-http-desktop-and-ffi-m17.md)

## Scope

### In Scope
1. **Client types & methods (`apps/web/src/lib/client/`):**
   - Add all M17 playlist & queue types (`Playlist`, `PlaylistSummary`, `PlaylistDetails`, `LoopMode`, `Queue`, `QueueSummary`, `QueueDetails`, `StartQueueRequest`, `PlaybackConfig` / `PlaybackPatch`) and wire `http.ts`, `tauri.ts`, `index.ts`, and `tests/fakes.ts` (keeping Desktop `the_interface_and_the_app_have_the_same_commands` green!).
2. **Upgraded `PlayerStore` & `PlayerBar.svelte`:**
   - Playing a track, album/edition, or playlist starts a persistent `Queue` via `startQueue(...)` and plays its active item.
   - Auto-advance: Web `<audio>` `ended` event calls `nextQueueItem(...)` and plays the returned item (stopping cleanly if `null`); Desktop uses native auto-advance + `playbackNext()` / `playbackPrevious()`.
   - Periodically refreshes active queue metadata while playing so remote additions (e.g. from phone) appear live!
   - `PlayerBar.svelte`: add **Previous**, **Next**, **Loop** (`off` → `queue` → `track`), and **Queue** button linking to `/queues`.
3. **Queue Actions Across Library Views:**
   - On `ReleaseView.svelte` / `TrackList.svelte` / `RecordingView.svelte`:
     - **Play album** (starts a new queue with all tracks of the edition), **Play next**, **Add to queue**, and **Play** on individual tracks (starts a queue from the edition starting at that track, or single-track queue for standalone recordings).
4. **Queues View (`apps/web/src/routes/QueuesView.svelte` *(new)* + nav item in `AppShell.svelte`):**
   - **Active Queue section:**
     - Shows queue name, originating device, loop control, **Shuffle** (destructive — shuffles upcoming items), **Sync to playlist** picker modal (rebuilds queue from playlist while keeping current track playing), and **Save as playlist** modal.
     - Ordered track list highlighting the active item, click any track to play it, move up / move down reorder buttons, and remove button.
   - **Saved Queues (History) section:**
     - Lists saved queues across all devices (showing device name, date, track count, duration, `live` badge) with **Resume** (adopts queue & starts playing its active track) and **Delete**.
5. **Settings → Playback (`apps/web/src/components/settings/Playback.svelte` *(new)* + `SettingsView.svelte` + `patch.ts`):**
   - Edit `queue_prune_min_duration_secs` (displayed in minutes, `0` = off), `queue_prune_min_tracks` (`0` = off), and `queue_max_saved` (`0` = unlimited) with live reload (no restart required!).

### Non-Goals
- Playlists UI & `docs/` updates (Task 005).
- Android UI (Task 006).

## Acceptance Criteria & Edge Cases
- Vitest tests cover:
  - Auto-advance on track end (both `off` stopping at end and `queue`/`track` looping), Next/Previous buttons, and `PlayerBar` controls.
  - Queues view: destructive Shuffle, reorder, remove, Sync to playlist, Save as playlist, and Resuming a saved queue from another device.
  - Settings → Playback `ConfigPatch` serialization.
- Desktop `the_interface_and_the_app_have_the_same_commands` test passes.
- `svelte-check`, `prettier --check`, `vitest run`, and `vite build` pass with zero warnings.

## Verification Commands
```bash
npm --prefix apps/web run check
npm --prefix apps/web run test
npm --prefix apps/web run build
cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
```
