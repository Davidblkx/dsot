# Task 007: CLI `dsot file import`, `organize`, and `write-tags` Commands

- **Milestone Index:** [m3/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 003: Milestone 3 — Local File Management](../../plans/003-milestone-3-local-file-management.md) (Phase 5)
- **ADRs:** [ADR 005](../../../docs/adr/005-local-file-import-organization-and-tagging.md)
- **Depends On:** Tasks 002, 003, 006

## Goal

Wire `dsot file import`, `dsot file organize`, and `dsot file write-tags` into `dsot-cli` (both human-readable and `--json` output) and add end-to-end CLI integration tests verifying the full Milestone 3 local file management workflow.

## Scope

### Files / Modules to Create or Modify
- `apps/cli/src/commands/file/import.rs` — `dsot file import <DIR> [--to <VOLUME>] [--move] [--write-tags] [--dry-run] [--as-is] [--mbid <ID>] [--min-confidence <FLOAT>]`.
- `apps/cli/src/commands/file/organize.rs` — `dsot file organize [VOLUME] [--dry-run]` (defaults to `"default"` volume).
- `apps/cli/src/commands/file/tags.rs` — `dsot file write-tags (<ASSET_ID> | --release <RELEASE_ID> | --volume <VOLUME>) [--force]`.
- `apps/cli/src/commands/file/mod.rs` — register `import`, `organize`, and `write-tags` subcommands.
- `apps/cli/src/commands/mb.rs` (or shared helper in `context.rs`) — configure `music_brainz` `base_url` from `config.musicbrainz.base_url` alongside `init_user_agent` when constructing `MusicBrainzCatalogProvider`.
- `apps/cli/tests/cli_m3_files.rs` — offline end-to-end CLI tests covering:
  - `file import --as-is --write-tags` (copy & move, album + albumless single)
  - `file import` with a local mock MusicBrainz HTTP server (`DSOT_MUSICBRAINZ_BASE_URL`!) proving automatic album matching, inbox routing on mismatch, and manual `--mbid` resolution!
  - `file organize --dry-run` and `file organize` after updating an artist/release name
  - `file write-tags` (normal update + `no_metadata` skip + `--force` override)
  - `file sync-to --artist` picking up an albumless single!

### Explicit Non-Goals
- Do **not** put matching, tag-writing, or organization logic in `apps/cli/`; call `dsot-core` functions only.
- Do **not** require live internet access in any CLI test (use local mock HTTP server via `DSOT_MUSICBRAINZ_BASE_URL`).

## Design Requirements

1. **`dsot file import` UX:**
   - Human output clearly lists each imported album (title, artist, match score or `as-is`, track count, destination volume) and each album routed to inbox (folder path, reason, suggested `--mbid` command hint!).
   - `--json` emits the serialized `ImportReport`.
   - `--mbid` and `--as-is` are mutually exclusive (`clap` `conflicts_with`).
2. **`dsot file organize` UX:**
   - Defaults to `"default"` volume if `VOLUME` is omitted.
   - On `--dry-run`, prints each planned `from -> to` move cleanly without modifying anything.
   - On real run, prints moved/unchanged/removed-dirs counts.
3. **`dsot file write-tags` UX:**
   - Accepts exactly one target: positional `<ASSET_ID>`, `--release <RELEASE_ID>`, or `--volume <VOLUME>`.
   - Prints updated, unchanged, `skipped_no_metadata`, and error counts (with a helpful hint about `--force` when `skipped_no_metadata > 0`).

## Acceptance Criteria & Edge Cases

- [ ] CLI E2E test with local mock MusicBrainz server (`DSOT_MUSICBRAINZ_BASE_URL`) verifies automatic album import, inbox routing for an unmatched album, and manual resolution with `--mbid`.
- [ ] CLI E2E test verifies `file import --as-is --write-tags`, `file organize --dry-run` + `file organize`, `file write-tags` (including `no_metadata` skip & `--force`), and `sync-to --artist` on an albumless single.
- [ ] All commands support `--json` and pass `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings`.

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p dsot-cli -- file --help
```
