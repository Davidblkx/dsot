# Task 002: CLI `dsot play`, HTTP `Range` Audio Streaming & CI/Docker Updates

- **Index:** [work/tasks/m15/index.md](./index.md)
- **Parent Plan:** [Plan 015](../../plans/015-milestone-15-single-track-playback.md)
- **ADR:** [ADR 008: Audio Playback Architecture](../../../docs/adr/008-audio-playback.md)
- **Depends On:** [Task 001](./001-core-playback-model-and-rust-engine.md)

## Scope

### In Scope
1. **CLI `dsot play <ID>` (`apps/cli/Cargo.toml`, `apps/cli/src/commands/play.rs` *(new)*, `apps/cli/src/main.rs`):**
   - Enable `default = ["audio"]` and `audio = ["dsot-core/audio"]` in `apps/cli/Cargo.toml`.
   - Add `dsot play <ID>` accepting either a `Recording` ID or an `AudioAsset` ID (plus optional `--volume <0..=100>`).
   - Resolves the track (fetches from peer/S3 if remote), plays it via `dsot_core::playback::AudioEngine`, prints track title/artist/codec and live elapsed/duration updates on TTY, and stops cleanly on `Ctrl-C`.
   - When compiled with `--no-default-features` (e.g. Docker headless image), `dsot play` exits with a clear message explaining that this binary was built without local audio playback support.
2. **HTTP Range Streaming (`apps/cli/src/http/files.rs` + `apps/cli/src/http/tests/`):**
   - Add `GET /api/v1/files/{id}/stream` behind `require_login` (add to `apps/cli/src/http/tests/auth.rs`).
   - Resolves the file via `state.app.prepare_playback(id).await?`.
   - Serves with `Content-Type` (`prepared.track.mime_type`), `Accept-Ranges: bytes`, `Cache-Control: private, max-age=3600`, and `Content-Length`.
   - Parses single HTTP `Range` headers (`bytes=start-end`, `bytes=start-`, `bytes=-suffix`):
     - Valid range → `206 Partial Content` + `Content-Range: bytes start-end/total` + streamed slice (never loads whole FLAC into RAM!).
     - Invalid / unsatisfiable range → `416 Range Not Satisfiable` + `Content-Range: bytes */total`.
     - No `Range` header → `200 OK` streaming the full file.
3. **Docker & CI/Release workflows:**
   - `Dockerfile`: build `dsot-cli` with `--no-default-features` so the multi-arch headless server image requires zero ALSA packages.
   - `.github/workflows/ci.yml`: install `libasound2-dev` and `pkg-config` on the `rust` and `desktop` Ubuntu jobs.
   - `.github/workflows/release.yml`: install `libasound2-dev` and `pkg-config` on Linux `cli` (`linux-x86_64`, `linux-aarch64`) and Linux `desktop` jobs.

### Non-Goals
- Multi-range (`multipart/byteranges`) HTTP responses (browsers only send single ranges for `<audio>`).
- Server-side transcoding.

## Acceptance Criteria & Edge Cases
- `cargo check -p dsot-cli --no-default-features` succeeds cleanly (proving Docker build works without ALSA).
- HTTP tests cover `GET /api/v1/files/{id}/stream`: `401` unauthenticated, `404` unknown asset, `200 OK` full stream with `Accept-Ranges: bytes` and `Content-Type`, `206 Partial Content` (explicit start-end, open-ended `start-`, suffix `-N`), and `416` out-of-bounds range.
- CLI test verifies `dsot play --help` and clear error on nonexistent ID.

## Verification Commands
```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo check -p dsot-cli --no-default-features
cargo test --workspace
```
