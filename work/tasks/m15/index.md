# Milestone 15 (`m15`) — Task Index & Implementation Log

- **Parent Plan:** [Plan 015: Milestone 15 — Single-Track Audio Playback Infrastructure](../../plans/015-milestone-15-single-track-playback.md)
- **Relevant ADRs:**
  - [ADR 008: Audio Playback Architecture](../../../docs/adr/008-audio-playback.md)
  - [ADR 004: Digital Audio Files, Storage Volumes, Health/Priority Resolution, and Pluggable Backends](../../../docs/adr/004-digital-files-and-storage-backends.md)

---

## Instructions for Implementors

Before writing code for any task in `work/tasks/m15/`:

1. **Read context first:** Review [README.md](../../../README.md), [AGENTS.md](../../../AGENTS.md), [ADR 008](../../../docs/adr/008-audio-playback.md), [Plan 015](../../plans/015-milestone-15-single-track-playback.md), and your specific task file.
2. **Check the Spec Changes & Deviations Log below** *before* starting.
3. **Respect core safety & hygiene invariants:**
   - **Feature gating:** `crates/core`'s native audio engine (`rodio` + `symphonia`) MUST stay behind the opt-in `audio` Cargo feature so `crates/ffi` (Android) and `dsot-cli --no-default-features` (Docker) compile with zero OS audio dependencies.
   - **Never hold the SQLite lock during audio decoding, playback, or remote file fetching.**
   - **Headless CI safety:** All unit/integration tests must pass on headless Linux machines with **no audio output device**!
   - **Zero SQLite schema migrations** (`schema_epoch` stays `1`).
   - **Code hygiene limits:** ≤ 300 non-test lines / ≤ 500 total lines per `.rs` file under `crates/*/src` and `apps/*/src`, ≤ 80 lines per function, cognitive complexity ≤ 15, ≤ 6 args, zero `.unwrap()`/`.expect()`/`panic!()` in prod code.
4. **Verify before finishing:**
   ```bash
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo clippy --workspace --all-targets --features dsot-core/audio -- -D warnings
   cargo check -p dsot-cli --no-default-features
   cargo test --workspace
   npm --prefix apps/web run check && npm --prefix apps/web run test && npm --prefix apps/web run build
   cargo clippy --locked --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings
   cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
   (cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug)
   ```
5. **Update this index when done:**
   - Mark your task's status in the table below (`[ ]` → `[x]`).
   - Log any intentional deviation in the **Spec Changes & Deviations Log** below.
   - Do **not** commit or push unless the user explicitly asks you to.

---

## Task Checklist & Dependency Order

| Done | Task | Summary | Depends On |
| :---: | --- | --- | --- |
| [x] | [001-core-playback-model-and-rust-engine.md](./001-core-playback-model-and-rust-engine.md) | `PlaybackTrack`/`PlaybackSnapshot`/`App::prepare_playback`, `playable_asset_id` on tracks & recordings, feature-gated `rodio`+`symphonia` `AudioEngine` on dedicated audio thread | — |
| [x] | [002-cli-play-http-range-stream-and-ci.md](./002-cli-play-http-range-stream-and-ci.md) | `dsot play <ID>`, `GET /api/v1/files/{id}/stream` with HTTP `Range` (`206`/`416`), `Dockerfile` (`--no-default-features`), Linux `libasound2-dev` in CI/release workflows | 001 |
| [x] | [003-desktop-playback-commands-and-ffi.md](./003-desktop-playback-commands-and-ffi.md) | Tauri `DesktopPlayback` controller & `playback_*` commands (`apps/desktop/src-tauri`), UniFFI `prepare_playback` bindings (`crates/ffi`) + offline tests | 001 |
| [x] | [004-web-desktop-player-bar-and-ui.md](./004-web-desktop-player-bar-and-ui.md) | Unified `PlayerStore` (Web HTML5 `<audio>` + Desktop Tauri driver), persistent bottom `PlayerBar` (Play/Pause/Stop/Seek/Volume/Mute/Fetching), Play buttons on tracks & recordings, Vitest tests | 002, 003 |
| [x] | [005-android-exoplayer-auto-ui-and-docs.md](./005-android-exoplayer-auto-ui-and-docs.md) | Media3 `ExoPlayer` inside `DsotMediaLibraryService` (background + Android Auto), `MediaController`-backed `PlayerBar` & track Play buttons, Android unit tests + lint, and `docs/` updates | 003 |

---

## Spec Changes & Deviations Log

Record every intentional deviation from the plan or task specification here so reviewers and downstream implementors stay aligned.

### Entry Template

```markdown
### Task NNN — <Short summary of change>
- **Spec said:** <What the task or plan originally specified>
- **Implemented instead:** <What was actually implemented>
- **Why:** <Concrete technical reason, crate constraint, or edge case discovered>
- **Impact on downstream tasks:** <None, or list affected task numbers and what they should do>
```

### Task 001 — Files without a recording can be played
- **Spec said:** `PlaybackTrack` has a `recording_id`.
- **Implemented instead:** It is optional. An unidentified file is named after the file.
- **Why:** Files in the inbox are not linked to a recording yet, and listening helps to identify them.
- **Impact on downstream tasks:** None.

### Task 001 — Opus is decoded with `ropus`
- **Spec said:** `rodio` + `symphonia` decode everything.
- **Implemented instead:** An own `OpusSource`: Symphonia reads the Ogg file, `ropus` (pure Rust) decodes it.
- **Why:** Symphonia 0.5 has no Opus decoder. The `opus-decoder` crate was too slow and wrong for 5.1.
- **Impact on downstream tasks:** None.

### Task 001 — API details
- **Spec said:** `prepare_playback` and an engine that is controlled without answers.
- **Implemented instead:** Engine methods return `Result<PlaybackSnapshot>`; `prepare_*_watched(id, &Progress)` can be cancelled; `SearchResults.playable_recordings` tells which hits have a file; the app tests are unit tests in `app/playback/tests.rs`.
- **Why:** Commands can answer with the new state. A download that nobody waits for has to stop. Search results need play buttons without a request per hit. The tests need `App::library`, which is not public.
- **Impact on downstream tasks:** 003–005 use them.

### Task 002 — `ServeFile` answers ranges; `dsot play` lets go of the library
- **Spec said:** Range handling for `GET /files/{id}/stream`; `dsot play` with the app.
- **Implemented instead:** `tower-http`'s `ServeFile` does the ranges. `dsot play` uses `FileSession` and closes it before the music starts. CI also checks the build without audio.
- **Why:** Less own code; the data directory is locked otherwise for as long as a track plays.
- **Impact on downstream tasks:** None.

### Task 003 — Preparing can be cancelled over FFI
- **Spec said:** `prepare_playback` and `prepare_recording_playback`.
- **Implemented instead:** Also `cancel_playback_preparation`, `playable_recordings` in the search results, and a new preparation gives up the last one.
- **Why:** Phones should not go on downloading a track that nobody waits for.
- **Impact on downstream tasks:** 005 uses it.

### Task 005 — How Android finds the file
- **Spec said:** Items are `asset:<id>` or `recording:<id>`, and are resolved to a `file://` `Uri` before they are played.
- **Implemented instead:** Items have a `dsot://asset/<id>` or `dsot://recording/<id>` address, which a Media3 `ResolvingDataSource` turns into the file while ExoPlayer loads. Cars still see `track:<id>`, whose recording is played. Tracks without a file are left out there. New permissions: `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_MEDIA_PLAYBACK`, `WAKE_LOCK`.
- **Why:** Buffering, errors, cancelling and playing again then work like for any other source. `track:<id>` knows its album. Android requires the permissions to play in the background.
- **Impact on downstream tasks:** None.

### Task 005 — No recording page on Android
- **Spec said:** A Play button in the recording detail.
- **Implemented instead:** Play buttons on the tracks of a release and on recordings in the search results.
- **Why:** The app has no page for a recording; choosing one opens its artist.
- **Impact on downstream tasks:** None.
