# Task 006: Provider-Agnostic CLI (`dsot catalog`) & Multi-Provider `dsot file import`

- **Milestone Index:** [m4/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 004: Milestone 4 — Multi-Provider Catalog](../../plans/004-milestone-4-multi-provider-catalog.md) (Phase 6)
- **ADRs:** [ADR 006](../../../docs/adr/006-multi-provider-catalog-and-external-ids.md)
- **Depends On:** Task 005

## Goal

Expose provider-agnostic catalog commands (`dsot catalog providers`, `dsot catalog search`, `dsot catalog import`) and multi-provider flags (`--provider`, `--release-id <provider:id>`) on `dsot file import` in `dsot-cli`—keeping `dsot mb` and `--mbid` working as aliases—verified end-to-end offline against multiple local mock HTTP servers.

## Scope

### Files / Modules to Create or Modify
- `apps/cli/src/commands/catalog.rs` — implement:
  - `dsot catalog providers` — lists configured providers in priority order with enabled/available status and reasons (e.g., `"discogs: unavailable (set DSOT_DISCOGS_TOKEN)"`).
  - `dsot catalog search <ALBUM> [--artist <NAME>] [--provider <NAME>] [--limit <N>]` — searches releases via the selected provider (or first available provider in `catalog.providers`).
  - `dsot catalog import <RELEASE_REF> [--provider <NAME>]` — accepts `<provider:id>` (or `<id>` with `--provider`) and imports the release via `save_catalog_release`.
- `apps/cli/src/commands/file/import.rs` — build `ProviderChain` from `context.config`, add `--provider <NAME>` and `--release-id <PROVIDER:ID>` (keeping `--mbid <UUID>` as a convenient alias for `--release-id musicbrainz:<UUID>`, conflicting with `--release-id` and `--as-is`), print winning provider per imported album, and format inbox manual-import hints using `--release-id <provider:id>`.
- `apps/cli/src/commands/mod.rs` & `apps/cli/src/main.rs` — register `catalog` subcommand while keeping `mb` intact.
- `apps/cli/tests/cli_m4_catalog.rs` — 100% offline CLI E2E tests spinning up two local mock HTTP servers (e.g., Deezer + MusicBrainz/Discogs via `DSOT_DEEZER_BASE_URL`, `DSOT_MUSICBRAINZ_BASE_URL`, `DSOT_DISCOGS_BASE_URL`, `DSOT_DISCOGS_TOKEN`):
  - `dsot catalog providers --json`
  - `dsot catalog search` & `dsot catalog import deezer:<id>` (idempotent on second import!)
  - `dsot file import` where primary provider returns HTTP `509` → automatically falls back to secondary provider and imports!
  - `dsot file import` where all providers miss → inbox item lists `provider:id` suggestion → manual `dsot file import <dir> --release-id discogs:<id>` imports and resolves the inbox item!

### Explicit Non-Goals
- Do **not** remove `dsot mb` or `--mbid`.
- Do **not** require live internet access in any test.

## Design Requirements

1. **Consistent CLI UX:**
   - Support global `--json` on every `dsot catalog` subcommand.
   - If `--provider discogs` is explicitly requested without `DSOT_DISCOGS_TOKEN`, fail with a clear, actionable error explaining how to configure the token.
   - `dsot catalog import` prints the imported artist, release title, provider, external ID, and track count.

## Acceptance Criteria & Edge Cases

- [ ] `dsot catalog providers --json`, `dsot catalog search --json`, and `dsot catalog import --json` all pass against offline mock servers.
- [ ] Re-importing `deezer:<id>` via `dsot catalog import` preserves the existing internal `EntityId` and creates zero duplicate releases/tracks.
- [ ] `dsot file import` automatically falls back from a 509-returning primary provider to the next configured provider and succeeds.
- [ ] Existing `dsot mb` and `dsot file import --mbid` tests continue passing unchanged.

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p dsot-cli -- catalog --help
cargo run -p dsot-cli -- file import --help
```
