# Task 009: CLI MusicBrainz Search & Import (`dsot mb`)

- **Milestone Index:** [m1/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 001: Milestone 1 Foundation](../../plans/001-milestone-1-foundation.md) (Phase 5)
- **ADRs:** [ADR 001](../../../docs/adr/001-sync-and-schema-evolution.md), [ADR 002](../../../docs/adr/002-configuration.md)
- **Depends On:** Tasks 001, 005, 008

## Goal

Add MusicBrainz lookup, search, and catalog import commands (`dsot mb search` and `dsot mb import`) wired through the rate-limited `music_brainz` crate, mapping MusicBrainz entities into DSOT's internal `EntityId` + optional `Mbid` domain model with idempotent deduplication by `Mbid`.

## Scope

### Files / Modules to Create or Modify
- `crates/core/src/musicbrainz/` (new module in `dsot-core`):
  - `mod.rs` — pure mapping functions converting `music_brainz::entities::{Artist, ReleaseGroup, Release, Recording}` into DSOT model structs + upsert/dedup logic in `LibraryService` (`import_artist_by_mbid`, `import_release_group_by_mbid`, `import_release_by_mbid`, `import_recording_by_mbid`) behind a small `MusicBrainzProvider` trait so import logic is **100% testable offline** with fixture JSON/structs!
- `crates/core/src/lib.rs` — export `pub mod musicbrainz;`.
- `apps/cli/src/commands/mb.rs` — `dsot mb search <artist|release-group|release|recording> <QUERY> [--limit N]` and `dsot mb import <artist|release-group|release|recording> <MBID>`.
- `apps/cli/src/commands/mod.rs` & `apps/cli/src/main.rs` — register `mb` subcommand.

### Explicit Non-Goals
- Do **not** bypass `music_brainz`'s shared rate-limited HTTP client.
- Do **not** require live internet access in `cargo test` (all automated tests must use offline fixtures / mock `MusicBrainzProvider`).
- Do **not** implement Deezer, Discogs, or audio-tag extraction yet (Milestones 2 & 4).

## Design Requirements

1. **User-Agent Configuration:**
   - Initialize `music_brainz::init_user_agent("dsot", CORE_VERSION, contact)` once using `config.musicbrainz.contact` (defaulting to the repo URL `"https://github.com/Davidblkx/dsot"` if unset), tolerating `UserAgentAlreadyInitialized`.
2. **Internal `EntityId` vs. `Mbid` Deduplication:**
   - Importing an entity by `Mbid` MUST:
     - Check if a non-deleted entity with that `Mbid` already exists in SQLite (`find_*_by_mbid`).
     - If it exists, **update** its metadata fields in place (preserving its existing internal `EntityId` and relationships) instead of creating duplicates!
     - If it does not exist, create a new `EntityId::new()` with `mbid = Some(mbid)`.
3. **Graph Import Behavior:**
   - `import_artist`: imports `Artist` + its `ArtistAlias` entries (deduplicated by `(artist_id, name)`).
   - `import_release_group`: imports `ReleaseGroup` and links (or imports) its primary `Artist`.
   - `import_release`: imports `Release`, links its `ReleaseGroup`/`Artist`, and imports included media `Track`s + `Recording`s when present in the lookup response.
   - `import_recording`: imports `Recording` (`title`, `duration_ms`, `isrc`).

## Acceptance Criteria & Edge Cases

- [ ] Offline unit/integration tests using fixture `music_brainz` responses verify mapping and persistence for Artist (+ aliases), ReleaseGroup, Release (+ tracks & recordings), and Recording.
- [ ] Re-importing the exact same `Mbid` twice does **not** create duplicate rows and preserves the original `EntityId`.
- [ ] Missing optional fields from MusicBrainz (e.g., no `sort_name`, no `barcode`, no `isrc`, unknown release group type) map cleanly without panicking or erroring.
- [ ] `dsot mb --help` displays `search` and `import` subcommands cleanly.

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p dsot-cli -- mb --help
```
