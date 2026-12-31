# ADR 008: Audio Playback Architecture

- **Status:** Accepted
- **Date:** 2026-12-31
- **Deciders:** David Pires

## Context

DSOT now manages catalog metadata, multi-backend local/S3/peer storage, and automatic cross-device sync across four target environments:

1. **Desktop app** (Tauri v2 on Linux, macOS, Windows)
2. **CLI** (`dsot` binary, also packaged into a headless multi-arch Docker image)
3. **Web UI** (browser client talking to `dsot serve --http`)
4. **Android app** (Kotlin + Jetpack Compose + Android Auto `MediaLibraryService`)

We want to build audio playback starting with **single-track playback** (play, pause, stop, seek, volume) in Milestone 15, while laying clean foundations for queues, playlists, gapless playback, and metered-network controls in subsequent milestones.

## Decision

### 1. Shared Playback Metadata & File Resolution in `dsot-core` (Zero Audio Deps)

`dsot-core` owns playback preparation and UI-agnostic playback models without requiring OS audio libraries by default:

- **`PlaybackTrack`:** Resolved track metadata (`asset_id`, `recording_id`, `title`, `artist`, `release_id`, `release_title`, `codec`, `duration_ms`, `byte_size`, `mime_type`).
- **`PlaybackState` / `PlaybackSnapshot`:** Unified state model (`Idle`, `Fetching`, `Playing`, `Paused`, `Stopped`, `Error`) with current track, `position_ms`, `duration_ms`, `volume` (`0.0..=1.0`), `muted`, and `error`.
- **On-demand file resolution (`App::prepare_playback` / `App::resolve_recording_asset`):** Reuses `FileFetcher` (local volumes → blob cache → paired Iroh peers → S3) to return a verified local file path. If the file is remote, it is fetched into the local blob cache with BLAKE3 verification before playback starts (cancellable if the user stops or switches tracks while fetching).

### 2. Platform-Native Audio Engines

Each environment uses the audio backend best suited to its constraints:

| Platform | Audio Engine | Transport / Source | Why |
| :--- | :--- | :--- | :--- |
| **Desktop (Tauri)** | Native Rust engine (`rodio` + `symphonia` behind `dsot-core`'s opt-in `audio` Cargo feature) | Direct verified local file path | Full codec coverage (FLAC, Opus, OGG, MP3, AAC/M4A, WAV) on Linux/macOS/Windows without WebKitGTK/GStreamer codec gaps; future-ready for gapless playback. |
| **CLI (`dsot play`)** | Same native Rust engine (`dsot-cli` default `audio` feature) | Direct verified local file path | Shares 100% of the Desktop playback engine. Headless Docker builds pass `--no-default-features` to omit ALSA/audio dependencies cleanly. |
| **Web (Browser)** | HTML5 `<audio>` element | `GET /api/v1/files/{id}/stream` with HTTP `Range` (`206 Partial Content`, `Accept-Ranges: bytes`) | Standard browser playback and instant seeking over HTTP behind `require_login` session auth. |
| **Android & Android Auto** | **Media3 `ExoPlayer`** inside `DsotMediaLibraryService` (replacing `NoPlayback`) | Verified local file `Uri` resolved via UniFFI (`prepare_playback`) | Native background playback, system notification & lockscreen controls, audio focus, headset/Bluetooth buttons, and Android Auto playback out of the box. |

### 3. Feature Gating & Build Hygiene

- `crates/core` exposes its native Rust audio engine behind an **opt-in `audio` Cargo feature** (off by default).
- `crates/ffi` (Android) never enables `audio` — Android cross-compilation has zero desktop audio dependencies.
- `apps/desktop/src-tauri` always enables `dsot-core/audio`.
- `apps/cli` enables `audio` by default (so `dsot play` works in released CLI binaries), while `Dockerfile` builds with `--no-default-features` so the headless server image requires no ALSA (`libasound2`) packages.
- Linux CI and release jobs install `libasound2-dev` and `pkg-config` for `rodio`/`cpal`.

### 4. Future Extensions (Explicitly Deferred)

- **Queues & playlists:** Milestone 16 will layer a queue/playlist controller on top of this single-track engine (Desktop/CLI engine will support pre-decoding the next track for gapless transitions; Android will populate `ExoPlayer`'s playlist).
- **Unmetered-only remote fetching:** A future network preference (especially on Android via `ConnectivityManager`) will let users restrict on-demand remote track fetches to unmetered/Wi-Fi connections.
- **Progressive streaming:** Fetching whole verified tracks into the blob cache is fast and corruption-free over LAN/Iroh; progressive streaming can be layered later if needed for very large files over slow links.

## Consequences

- **Positive:** Consistent codec support across Linux/macOS/Windows Desktop & CLI; clean headless Docker and Android FFI builds; first-class Android background & Android Auto playback from day one; single Svelte player bar UI works seamlessly across both Web (HTML5 `<audio>`) and Desktop (Tauri native engine commands).
- **Negative / Trade-offs:** Maintaining two frontend playback drivers in `apps/web` (HTML5 `<audio>` for HTTP mode vs. Tauri commands for Desktop mode) behind one shared `PlayerStore` abstraction, and adding `libasound2-dev` to Linux CI/release runners.
