# Task 003: Desktop (Tauri) Playback Commands & UniFFI Playback Bindings

- **Index:** [work/tasks/m15/index.md](./index.md)
- **Parent Plan:** [Plan 015](../../plans/015-milestone-15-single-track-playback.md)
- **ADR:** [ADR 008: Audio Playback Architecture](../../../docs/adr/008-audio-playback.md)
- **Depends On:** [Task 001](./001-core-playback-model-and-rust-engine.md)

## Scope

### In Scope
1. **Desktop Tauri playback (`apps/desktop/src-tauri/`):**
   - Enable `features = ["audio"]` on the `dsot-core` dependency in `apps/desktop/src-tauri/Cargo.toml` (and update `apps/desktop/src-tauri/Cargo.lock`).
   - Add `DesktopPlayback` controller (in `apps/desktop/src-tauri/src/playback.rs` or `commands/playback.rs`) stored in `DesktopState`:
     - Holds `AudioEngine` plus a generation/cancellation guard for in-flight remote fetches: if the user calls `playback_stop` or starts a different track while fetching, the previous fetch is cancelled/ignored cleanly.
     - Sets snapshot status to `Fetching` while resolving a remote file, transitions to `Playing` once handed to `AudioEngine`, or `Error` with a clear message on failure.
     - Stops playback cleanly when `DesktopState::close()` is called.
   - Register Tauri commands in `apps/desktop/src-tauri/src/lib.rs`:
     - `playback_play(asset_id: String) -> PlaybackSnapshot`
     - `playback_play_recording(recording_id: String) -> PlaybackSnapshot`
     - `playback_pause() -> PlaybackSnapshot`
     - `playback_resume() -> PlaybackSnapshot`
     - `playback_stop() -> PlaybackSnapshot`
     - `playback_seek(position_ms: u64) -> PlaybackSnapshot`
     - `playback_set_volume(volume: f32) -> PlaybackSnapshot`
     - `playback_set_muted(muted: bool) -> PlaybackSnapshot`
     - `playback_state() -> PlaybackSnapshot`
2. **UniFFI bindings (`crates/ffi/`):**
   - Keep `dsot-core` WITHOUT the `audio` feature in `crates/ffi/Cargo.toml`!
   - Add `crates/ffi/src/playback.rs` *(new)* and export from `crates/ffi/src/lib.rs`:
     - `FfiPreparedTrack` (`asset_id`, `recording_id`, `title`, `artist`, `release_id`, `release_title`, `codec`, `mime_type`, `path`, `duration_ms`, `byte_size`).
     - `DsotApp::prepare_playback(&self, asset_id: String) -> Result<FfiPreparedTrack>`
     - `DsotApp::prepare_recording_playback(&self, recording_id: String) -> Result<FfiPreparedTrack>`
   - Add `playable_asset_id: Option<String>` to FFI `TrackDetails` and `RecordingDetails` in `crates/ffi/src/library.rs` / `records.rs`.

### Non-Goals
- Svelte Web/Desktop UI (Task 004).
- Android ExoPlayer & Kotlin UI (Task 005).

## Acceptance Criteria & Edge Cases
- Desktop command tests (`apps/desktop/src-tauri/tests/commands.rs`) verify command parity (`the_interface_and_the_app_have_the_same_commands` if applicable once Task 004 wires TS, or state/volume/mute/stop/error-handling tests offline on headless CI).
- `crates/ffi/tests/` verifies `prepare_playback`, `prepare_recording_playback`, `playable_asset_id`, and clear error for missing audio.
- `crates/ffi` builds with zero `rodio`/`cpal`/ALSA dependencies.

## Verification Commands
```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p dsot-ffi
cargo clippy --locked --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
```
