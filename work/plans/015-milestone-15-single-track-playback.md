# Plan 015: Milestone 15 — Single-Track Audio Playback Infrastructure

- **Status:** Approved
- **Tasks:** [work/tasks/m15/index.md](../tasks/m15/index.md)
- **ADRs:**
  - [ADR 008: Audio Playback Architecture](../../docs/adr/008-audio-playback.md)
  - [ADR 004: Digital Audio Files, Storage Volumes, Health/Priority Resolution, and Pluggable Backends](../../docs/adr/004-digital-files-and-storage-backends.md)
- **References:**
  - [README.md](../../README.md)

## Goal

Deliver reliable, single-track audio playback (**Play, Pause, Stop, Seek, Volume/Mute**) across **Core, CLI (`dsot play`), Web, Desktop (Tauri), and Android (including Android Auto & background playback)** — resolving local, cached, peer (Iroh), and S3 audio files on demand via `FileFetcher`, without queues or playlists yet.

### Definition of Done

1. **Core Playback Model & Native Rust Audio Engine (`crates/core`):**
   - UI-agnostic playback types (`PlaybackTrack`, `PlaybackState`, `PlaybackSnapshot`, `PreparedTrack`) and `App::prepare_playback(asset_id)` / `App::prepare_recording_playback(recording_id)` (always compiled, zero audio deps).
   - Native Rust single-track engine (`rodio` + `symphonia` behind opt-in `audio` feature on `dsot-core`): play local file, pause, resume, stop, seek (`position_ms`), set volume (`0.0..=1.0`), mute/unmute, live `PlaybackSnapshot` polling, and clean shutdown on drop.
   - Supports cancelling an in-flight remote fetch if the user hits Stop or starts another track.
2. **CLI (`dsot play`) & HTTP Streaming (`apps/cli`):**
   - `dsot play <RECORDING_OR_ASSET_ID>` (enabled by default `audio` feature; prints helpful error if compiled without `audio`, e.g. inside Docker). Resolves recording or audio asset, fetches if remote, plays via native engine with live elapsed/duration display and clean Ctrl-C stop.
   - `GET /api/v1/files/{id}/stream` (behind `require_login`): resolves/fetches the asset via `App::prepare_playback`, serves with accurate `Content-Type`, `Accept-Ranges: bytes`, `Content-Length`, and full HTTP `Range` (`206 Partial Content` / `416 Range Not Satisfiable`) support for browser seeking.
   - `GET /api/v1/recordings/{id}/playable` (or include primary `playable_asset_id` on `RecordingDetails` & `TrackDetails` so every UI knows which tracks have audio and can start playback in one click!).
   - Update `Dockerfile` (`--no-default-features`), `.github/workflows/ci.yml`, and `.github/workflows/release.yml` (`libasound2-dev` + `pkg-config` on Linux runners).
3. **Desktop (Tauri) Native Playback (`apps/desktop/src-tauri`):**
   - Holds a `NativePlayer` (`dsot-core` with `audio` feature) in `DesktopState`.
   - Tauri commands: `playback_play(asset_id)`, `playback_pause()`, `playback_resume()`, `playback_stop()`, `playback_seek(position_ms)`, `playback_set_volume(volume)`, `playback_set_muted(muted)`, `playback_state()`.
   - Stopping/closing the app cleanly stops audio playback.
4. **Web & Desktop Player UI (`apps/web`):**
   - Unified `PlayerStore` (`apps/web/src/lib/stores/player.svelte.ts`) with two clean drivers:
     - **Web (`http` mode):** HTML5 `<audio>` streaming from `/api/v1/files/{id}/stream` (with volume, mute, seek, pause, stop, loading/error states).
     - **Desktop (`tauri` mode):** Calls Tauri `playback_*` commands and polls `playback_state()` while playing/fetching.
   - Persistent bottom **PlayerBar** component (`apps/web/src/components/PlayerBar.svelte`) rendered in `AppShell.svelte` whenever a track is loaded: track title, artist, album link, Play/Pause, Stop, Seek slider with elapsed / duration, Volume slider + Mute button, and Fetching/Error status.
   - **Play** buttons on `TrackList.svelte` (Release view), `RecordingView.svelte`, and `SearchView.svelte` (for recordings with an audio asset).
5. **Android & Android Auto Playback (`crates/ffi` + `apps/android`):**
   - UniFFI bindings (`crates/ffi`): `prepare_playback(asset_id)` and `prepare_recording_playback(recording_id)` returning `FfiPreparedTrack` (verified local file path + metadata), plus `playable_asset_id` on tracks/recordings.
   - Add `media3-exoplayer` to `apps/android/gradle/libs.versions.toml` & `apps/android/app/build.gradle.kts`.
   - Replace `NoPlayback` / `SilentPlayer` in `DsotMediaLibraryService` with a real **Media3 `ExoPlayer`** delegate (`ExoPlayback`) that resolves DSOT media items via `DsotRepository.preparePlayback(...)` (fetching remote files into cache on demand) and plays them with full background service, notification/lockscreen controls, audio focus, and **Android Auto** support.
   - Persistent bottom **PlayerBar** composable in `DsotAppScaffold` connected via `MediaController` to `DsotMediaLibraryService` (track title/artist, Play/Pause, Stop, Seek slider with elapsed/duration, Fetching/Error state) + Play buttons on Release tracks and Recording detail.
6. **Docs:** Add `docs/adr/008-audio-playback.md` (linked from `docs/adr/README.md`) and update `docs/guide/` + `docs/reference/{cli,http-api}.md` + `docs/dev/building.md`.

### Explicit Non-Goals

- Playback queues, "Play album" / "Next" / "Previous", shuffle, repeat, or playlists (Milestone 16).
- Gapless cross-track transitions (Milestone 16).
- Unmetered / Wi-Fi-only remote fetch toggle (future milestone, noted in ADR 008).
- Transcoding on the server (DSOT serves original audio files as-is).
- Casting (Chromecast / AirPlay / DLNA).

---

## Phase 1: Core Playback Resolution & Native Rust Audio Engine (`crates/core`)

**Modules:**
- `crates/core/Cargo.toml` (add optional `rodio` with `symphonia-all` behind `audio` feature)
- `crates/core/src/playback/mod.rs` *(new)* — `PlaybackTrack`, `PlaybackStatus`, `PlaybackSnapshot`, `PreparedTrack`, `mime_type_for_codec`
- `crates/core/src/playback/engine.rs` *(new, `#[cfg(feature = "audio")]`)* — `AudioEngine` wrapping `rodio` (`OutputStream` + `Sink` on a dedicated audio thread so `AudioEngine` is `Send + Sync`!), supporting `play_file`, `pause`, `resume`, `stop`, `seek`, `set_volume`, `set_muted`, `snapshot()`, and automatic end-of-track transition to `Stopped`
- `crates/core/src/app/playback.rs` *(new)* — `App::prepare_playback(asset_id)` & `App::prepare_recording_playback(recording_id)` (fetches via `FileFetcher` if not local, respects `Progress` cancellation, picks best available asset for a recording), plus `playable_asset_id: Option<EntityId>` on `TrackDetails` and `RecordingDetails`

**Key Edge Cases:**
- `rodio::OutputStream` is `!Send` on some platforms (CoreAudio/WASAPI): run the output stream on a dedicated OS thread communicating via `std::sync::mpsc` commands + `Arc<Mutex<PlaybackSnapshot>>` state! That makes `AudioEngine` cleanly `Send + Sync` across Tokio, Tauri, and CLI, and gracefully handles headless machines with no audio device (returns a clear `DsotError::Playback(...)` error instead of panicking).
- Seeking on formats where duration/seek fails returns a clean error without crashing the audio thread.
- Volume is clamped to `0.0..=1.0`; mute remembers previous volume so unmuting restores it.

---

## Phase 2: CLI `dsot play`, HTTP Range Streaming & CI/Docker Updates (`apps/cli`, `Dockerfile`, `.github/`)

**Modules:**
- `apps/cli/Cargo.toml` — `default = ["audio"]`, `audio = ["dsot-core/audio"]`
- `apps/cli/src/commands/play.rs` *(new)* + `apps/cli/src/main.rs` — `dsot play <ID>` (accepts `Recording` or `AudioAsset` ID, fetches if remote, plays with elapsed/duration progress line, clean `Ctrl-C` stop; when built without `audio` feature, prints a clear message explaining this binary was built headless)
- `apps/cli/src/http/files.rs` — `GET /api/v1/files/{id}/stream`:
  - Behind `require_login`.
  - Resolves local/cached/remote file via `App::prepare_playback`.
  - Supports single byte-range requests (`Range: bytes=start-end`, `bytes=start-`, `bytes=-suffix`), returning `206 Partial Content` with `Content-Range`, `Content-Length`, `Accept-Ranges: bytes`, and codec-accurate `Content-Type` (`audio/flac`, `audio/mpeg`, `audio/ogg`, `audio/mp4`, `audio/wav`, etc.). Returns `416` on invalid ranges and `200 OK` when no `Range` header is sent.
- `Dockerfile`: build `dsot-cli` with `--no-default-features` so headless server images need zero ALSA packages.
- `.github/workflows/ci.yml` & `.github/workflows/release.yml`: install `libasound2-dev` and `pkg-config` on Linux runners where `dsot-cli` or `dsot-desktop` is built.

---

## Phase 3: Desktop (Tauri) Playback Commands & UniFFI Bindings (`apps/desktop/src-tauri`, `crates/ffi`)

**Modules:**
- `apps/desktop/src-tauri/Cargo.toml` — enable `dsot-core/audio`
- `apps/desktop/src-tauri/src/commands/playback.rs` *(new)* + `state.rs` + `lib.rs`
  - `DesktopPlayback` controller holding `AudioEngine` + in-flight fetch cancellation token (starting a new track or calling `stop` cancels any active remote fetch immediately).
  - Commands: `playback_play`, `playback_play_recording`, `playback_pause`, `playback_resume`, `playback_stop`, `playback_seek`, `playback_set_volume`, `playback_set_muted`, `playback_state`.
- `crates/ffi/src/playback.rs` *(new)* + `crates/ffi/src/library.rs` + `crates/ffi/src/lib.rs`
  - `FfiPreparedTrack` (`asset_id`, `recording_id`, `title`, `artist`, `release_id`, `release_title`, `path`, `mime_type`, `duration_ms`).
  - `DsotApp::prepare_playback(asset_id)` and `DsotApp::prepare_recording_playback(recording_id)`.
  - Add `playable_asset_id: Option<String>` to FFI `TrackDetails` and `RecordingDetails`.

---

## Phase 4: Web & Desktop Player UI (`apps/web`)

**Modules:**
- `apps/web/src/lib/client/{types,index,http,tauri}.ts` — `PlaybackSnapshot`, `PlaybackTrack`, `playable_asset_id` on track/recording details, Desktop `playback*` client methods, and Web stream URL helper `/api/v1/files/{id}/stream`.
- `apps/web/src/lib/stores/player.svelte.ts` *(new)* — unified reactive `player` store supporting both Web (`HTMLAudioElement`) and Desktop (Tauri `playback*` commands + polling while playing/fetching), persisting volume/mute in `localStorage`.
- `apps/web/src/components/PlayerBar.svelte` *(new)* + `apps/web/src/components/AppShell.svelte` — persistent bottom bar when a track is loaded (title, artist, album link, Play/Pause, Stop, seek slider with `mm:ss / mm:ss`, volume slider + mute toggle, Fetching spinner / error notice).
- Add Play buttons to `TrackList.svelte` (Release view), `RecordingView.svelte`, and `SearchView.svelte`.
- Vitest tests covering both Web (`HTMLAudioElement`) and Desktop (Tauri) player store modes, seek/volume/mute/stop, and `PlayerBar` rendering.

---

## Phase 5: Android Media3 ExoPlayer, Android Auto & Player UI + Docs (`apps/android`, `docs/`)

**Modules:**
- `apps/android/gradle/libs.versions.toml` & `apps/android/app/build.gradle.kts` — add `androidx.media3:media3-exoplayer`.
- `apps/android/app/src/main/java/pt/davidpires/dsot/auto/ExoPlayback.kt` *(new)* + `DsotMediaLibraryService.kt` + `DsotMediaTree.kt`:
  - Replace `NoPlayback` with a real `ExoPlayer`-backed `PlaybackDelegate` configured with `AudioAttributes` (`USAGE_MEDIA`, `CONTENT_TYPE_MUSIC`, `handleAudioFocus = true`, `handleAudioBecomingNoisy = true`).
  - Resolve `MediaItem` (`dsot://recording/<id>` or `dsot://asset/<id>`) asynchronously via `DsotRepository.preparePlayback(...)` / `prepareRecordingPlayback(...)` into local `file://` `Uri` + `MediaMetadata` (title, artist, album), enabling seamless single-track playback in both the phone UI and **Android Auto**.
- `apps/android/app/src/main/java/pt/davidpires/dsot/ui/player/PlayerController.kt` *(new)* & `PlayerBar.kt` *(new)* + `DsotAppScaffold.kt`:
  - Connects to `DsotMediaLibraryService` via Media3 `MediaController`.
  - Compact bottom `PlayerBar` showing track title, artist, Fetching/Buffering indicator, Play/Pause, Stop, and Seek slider with elapsed/duration.
  - Play buttons on Release tracks (`ArtistPane.kt` / `ReleasePane`) and Recording detail.
- Android unit tests (`ExoPlayback` / `PlayerController` state tests) + `:app:lintDebug`.
- **Docs:** Link `docs/adr/008-audio-playback.md` in `docs/adr/README.md`, add `docs/guide/playback.md` (and `docs/SUMMARY.md`), and update `docs/reference/{cli,http-api}.md` and `docs/dev/building.md`.

---

## Verification Matrix

1. **Core & Audio Engine Tests:** `cargo test --workspace` proves `prepare_playback` (local, cache, remote peer fetch + cancel), `PlaybackTrack` metadata resolution, and `AudioEngine` state machine / volume / mute / missing-device error handling (offline, works on headless CI runners without an audio card!).
2. **HTTP Range & CLI Tests:** `GET /api/v1/files/{id}/stream` tests for `200`, `206 Partial Content` (middle, open-ended, suffix ranges), `416`, `401` without auth, and `Content-Type`; CLI `dsot play --help` and error-path tests; verify `cargo check -p dsot-cli --no-default-features` compiles cleanly (Docker headless mode).
3. **Desktop & FFI Tests:** `cargo clippy/test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml` and `crates/ffi/tests/`.
4. **Web & Android:** `npm --prefix apps/web run check && test && build`, `cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug`.
5. **Docs:** Zero broken relative Markdown links across `docs/`.

---

## Proposed Task Breakdown (`work/tasks/m15/` — After Plan Approval)

1. `001-core-playback-model-and-rust-engine.md` — `PlaybackTrack`/`PlaybackSnapshot`/`App::prepare_playback`, `playable_asset_id` on tracks/recordings, and feature-gated `rodio`+`symphonia` `AudioEngine` on a dedicated audio thread + unit/integration tests.
2. `002-cli-play-http-range-stream-and-ci.md` — `dsot play <ID>` CLI command, `GET /api/v1/files/{id}/stream` with HTTP `Range` (`206`/`416`), `Dockerfile` (`--no-default-features`), and Linux `libasound2-dev` CI/release workflow updates + tests.
3. `003-desktop-playback-commands-and-ffi.md` — Tauri `DesktopPlayback` controller & `playback_*` commands (`apps/desktop/src-tauri`), UniFFI `prepare_playback` bindings (`crates/ffi`) + offline tests.
4. `004-web-desktop-player-bar-and-ui.md` — Unified `PlayerStore` (Web HTML5 `<audio>` + Desktop Tauri driver), persistent bottom `PlayerBar` (Play/Pause/Stop/Seek/Volume/Mute/Fetching), Play buttons on tracks & recordings, Vitest tests.
5. `005-android-exoplayer-auto-ui-and-docs.md` — Media3 `ExoPlayer` inside `DsotMediaLibraryService` (background + Android Auto), `MediaController`-backed `PlayerBar` & track Play buttons, Android unit tests + lint, and `docs/` updates.
