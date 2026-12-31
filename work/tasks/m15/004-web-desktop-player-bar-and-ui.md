# Task 004: Web & Desktop Player Store, Bottom PlayerBar & Track Play Controls (`apps/web`)

- **Index:** [work/tasks/m15/index.md](./index.md)
- **Parent Plan:** [Plan 015](../../plans/015-milestone-15-single-track-playback.md)
- **ADR:** [ADR 008: Audio Playback Architecture](../../../docs/adr/008-audio-playback.md)
- **Depends On:** [Task 002](./002-cli-play-http-range-stream-and-ci.md), [Task 003](./003-desktop-playback-commands-and-ffi.md)

## Scope

### In Scope
1. **Client types & drivers (`apps/web/src/lib/client/`):**
   - Add `PlaybackStatus`, `PlaybackTrack`, `PlaybackSnapshot` to `types.ts`; add `playable_asset_id: Id | null` to `TrackDetails` and `RecordingDetails`.
   - Extend `DsotClient` (`index.ts`, `http.ts`, `tauri.ts`, `tests/fakes.ts`):
     - `http.ts`: `streamUrl(assetId)` returning `/api/v1/files/${assetId}/stream` (or respecting configured remote base URL).
     - `tauri.ts`: invoke all `playback_*` commands (`playbackPlay`, `playbackPlayRecording`, `playbackPause`, `playbackResume`, `playbackStop`, `playbackSeek`, `playbackSetVolume`, `playbackSetMuted`, `playbackState`). Ensure `the_interface_and_the_app_have_the_same_commands` in `apps/desktop/src-tauri/tests/commands.rs` stays green!
2. **Unified reactive `PlayerStore` (`apps/web/src/lib/stores/player.svelte.ts` *(new)*):**
   - Single UI-facing API: `playAsset(track)`, `playRecording(recordingId, meta?)`, `togglePlayPause()`, `stop()`, `seek(positionMs)`, `setVolume(volume)`, `toggleMute()`, plus reactive `snapshot` (`status`, `track`, `position_ms`, `duration_ms`, `volume`, `muted`, `error`).
   - Persists `volume` and `muted` in `localStorage` (`dsot.player.volume`, `dsot.player.muted`).
   - **Web driver (`mode === 'http'`):** manages a single `HTMLAudioElement` (`src = client.streamUrl(assetId)`), tracks `timeupdate`, `loadedmetadata`, `waiting`/`playing`/`pause`/`ended`/`error` events, handles seek, volume, mute, and clean stop.
   - **Desktop driver (`mode === 'tauri'`):** delegates to Tauri `playback_*` commands and polls `playbackState()` (~250ms while `playing`/`fetching`, stopped when idle/paused/stopped).
3. **Persistent bottom `PlayerBar` (`apps/web/src/components/PlayerBar.svelte` *(new)* + `AppShell.svelte`):**
   - Rendered at the bottom of `AppShell.svelte` whenever `player.snapshot.status !== 'idle'` (with appropriate bottom padding so main content & mobile bottom nav are never obscured).
   - Displays:
     - Track title, artist, optional link to release/recording.
     - **Play / Pause** button (shows loading/fetching indicator while `status === 'fetching'`).
     - **Stop** button (stops playback and dismisses or resets the bar cleanly).
     - **Seek slider** (`<input type="range">`) with formatted elapsed / total duration (`mm:ss`).
     - **Volume slider** + **Mute** toggle button.
     - Inline error notice if playback/fetching fails.
4. **Play buttons in Library views:**
   - `apps/web/src/components/TrackList.svelte` (Release view): show a Play/Pause button on tracks where `playable_asset_id != null` (highlighting the currently playing track).
   - `apps/web/src/routes/RecordingView.svelte`: Play button when the recording has a playable asset (and Play per audio file copy if listed).
   - `apps/web/src/routes/SearchView.svelte`: Play button on playable recording hits (or link cleanly if recording list doesn't include `playable_asset_id` — check `Recording` / `SearchResults` and keep it simple).

### Non-Goals
- Play queue, "Play album", Next/Previous buttons, shuffle, repeat, or playlists (Milestone 16).
- Android UI (Task 005).

## Acceptance Criteria & Edge Cases
- Vitest tests (`apps/web/tests/player.test.ts` *(new)*) cover:
  - Web HTML5 `<audio>` driver: play, pause/resume, seek, volume/mute persistence, stop, and error state.
  - Desktop Tauri driver: play, pause, resume, seek, volume, mute, stop, and polling updates.
  - `PlayerBar` rendering (title/artist, Play/Pause/Stop/Seek/Volume/Mute controls, Fetching state, Error state) and TrackList Play button interaction.
- Desktop `the_interface_and_the_app_have_the_same_commands` test passes.
- `svelte-check`, `prettier --check`, `vitest run`, and `vite build` all pass with zero warnings.

## Verification Commands
```bash
npm --prefix apps/web run check
npm --prefix apps/web run test
npm --prefix apps/web run build
cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
```
