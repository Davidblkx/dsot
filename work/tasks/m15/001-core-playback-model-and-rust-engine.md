# Task 001: Core Playback Model, Remote File Resolution & Native Rust Audio Engine (`crates/core`)

- **Index:** [work/tasks/m15/index.md](./index.md)
- **Parent Plan:** [Plan 015](../../plans/015-milestone-15-single-track-playback.md)
- **ADR:** [ADR 008: Audio Playback Architecture](../../../docs/adr/008-audio-playback.md)
- **Depends On:** None

## Scope

### In Scope
1. **UI-agnostic playback model (`crates/core/src/playback/mod.rs` *(new)*, always compiled):**
   - `PlaybackStatus`: `Idle`, `Fetching`, `Playing`, `Paused`, `Stopped`, `Error` (`snake_case` serde).
   - `PlaybackTrack`: `asset_id: EntityId`, `recording_id: EntityId`, `title: String`, `artist: Option<String>`, `release_id: Option<EntityId>`, `release_title: Option<String>`, `codec: String`, `mime_type: String`, `duration_ms: Option<u64>`, `byte_size: u64`.
   - `PlaybackSnapshot`: `status: PlaybackStatus`, `track: Option<PlaybackTrack>`, `position_ms: u64`, `duration_ms: Option<u64>`, `volume: f32` (`0.0..=1.0`), `muted: bool`, `error: Option<String>`.
   - `PreparedTrack`: `track: PlaybackTrack`, `path: PathBuf`, `downloaded: bool`.
   - `mime_type_for_codec(codec: &str) -> &'static str` covering `flac`, `mp3`, `opus`, `ogg`, `vorbis`, `m4a`, `aac`, `alac`, `mp4`, `wav` (fallback `application/octet-stream`).
2. **Track/recording playback hints & resolution (`crates/core/src/app/playback.rs` *(new)*, `crates/core/src/app/library_types.rs`):**
   - Add `pub playable_asset_id: Option<EntityId>` to `TrackDetails` and `RecordingDetails` (populated cleanly from non-deleted `audio_assets` for each recording).
   - Add `App::prepare_playback(&self, asset_id: EntityId) -> Result<PreparedTrack>` and `App::prepare_recording_playback(&self, recording_id: EntityId) -> Result<PreparedTrack>` (plus cancellable variants taking `&Progress` or cancel token if helpful for Desktop/CLI).
   - Reuses `FileFetcher` (local volumes → blob cache → reachable paired Iroh peers → S3), verifies BLAKE3, and never holds the SQLite lock during file/network I/O.
3. **Feature-gated native Rust audio engine (`crates/core/Cargo.toml`, `crates/core/src/playback/engine.rs` *(new)*):**
   - Add optional `rodio` (with `symphonia-all` / codec features for FLAC, MP3, Opus, OGG, AAC/M4A, WAV) gated behind `[features] audio = ["dep:rodio"]` in `crates/core/Cargo.toml` (OFF by default!).
   - Add `DsotError::Playback(String)` variant to `crates/core/src/error.rs`.
   - Implement `AudioEngine` (`Send + Sync`, cheap handle or `Mutex`-safe) backed by a dedicated OS audio thread (so `!Send` `rodio::OutputStream` works seamlessly on Linux, macOS, and Windows):
     - Commands: `play(track: PlaybackTrack, path: PathBuf)`, `pause()`, `resume()`, `stop()`, `seek(position_ms: u64)`, `set_volume(volume: f32)`, `set_muted(muted: bool)`, `snapshot() -> PlaybackSnapshot`.
     - Lazily opens the audio output stream on first `play` (so constructing `AudioEngine` never fails on headless machines without an audio card, and `play` returns a clean `DsotError::Playback(...)` if no output device is available).
     - Tracks elapsed playback position accurately across pause/resume/seek, automatically transitions to `Stopped` when the track finishes, clamps volume to `0.0..=1.0`, and remembers volume across mute/unmute.
     - Shuts down the audio thread cleanly on `Drop`.

### Non-Goals
- Queues, playlists, or gapless cross-track transitions (Milestone 16).
- CLI, HTTP, Desktop, FFI, Web, or Android wiring (Tasks 002–005).

## Acceptance Criteria & Edge Cases
- `crates/core` compiles cleanly both **without** `audio` (default, zero `rodio`/`cpal` deps) and **with** `--features audio`.
- Unit tests cover `mime_type_for_codec`, `AudioEngine` state/volume/mute clamping, `prepare_playback` for local and remote (2-node Iroh peer) files, `prepare_recording_playback` error when a recording has no audio asset, and `playable_asset_id` on `TrackDetails` / `RecordingDetails`.
- All tests pass on headless CI runners without an audio device.

## Verification Commands
```bash
cargo fmt --all --check
cargo clippy -p dsot-core --all-targets -- -D warnings
cargo clippy -p dsot-core --all-targets --features audio -- -D warnings
cargo test -p dsot-core
cargo test -p dsot-core --features audio
```
