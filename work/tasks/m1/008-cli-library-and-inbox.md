# Task 008: CLI Library Organization, Inbox, and Search (`dsot-cli`)

- **Milestone Index:** [m1/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 001: Milestone 1 Foundation](../../plans/001-milestone-1-foundation.md) (Phase 5)
- **ADRs:** [ADR 001](../../../docs/adr/001-sync-and-schema-evolution.md), [ADR 002](../../../docs/adr/002-configuration.md), [ADR 003](../../../docs/adr/003-runtime-and-node-topology.md)
- **Depends On:** Tasks 001, 005, 007 (identity helper for `dsot init`)

## Goal

Wire `dsot-cli` (`apps/cli/`) to `dsot-core::storage::LibraryService` so users can initialize a local node and organize their music library, manage their inbox, and run instant FTS5 searches from the terminal.

## Scope

### Files / Modules to Create or Modify
- `apps/cli/src/main.rs` — dispatch subcommands cleanly, initialize `env_logger` respecting resolved `config.log.level`, emit any config warnings to stderr.
- `apps/cli/src/commands/` — modular CLI command handlers:
  - `mod.rs`
  - `init.rs` — `dsot init [--name <NAME>]`
  - `config.rs` — move existing `config` command handlers here cleanly
  - `artist.rs` — `dsot artist {add, list, show, update, delete, alias-add}`
  - `release_group.rs` — `dsot release-group {add, list, show, delete}`
  - `release.rs` — `dsot release {add, list, show, delete}`
  - `recording.rs` — `dsot recording {add, list, show, delete}`
  - `track.rs` — `dsot track {add, list, delete}`
  - `inbox.rs` — `dsot inbox {add, list, resolve, fail, reopen, delete}`
  - `search.rs` — `dsot search <QUERY>`
- `apps/cli/tests/cli_library.rs` — end-to-end CLI integration tests running the compiled `dsot` binary against a temporary `--data-dir`.

### Explicit Non-Goals
- Do **not** implement MusicBrainz CLI import yet (Task 009).
- Do **not** implement `dsot device` / `dsot sync` / `dsot serve` yet (Task 010).
- Do **not** put business logic or SQL inside `apps/cli/`; call `dsot-core` services only.

## Design Requirements

1. **`dsot init`:**
   - Creates `data_dir` if missing, initializes `device.key`, opens/migrates SQLite DB, and prints the new `library_id`, `device_id` (`EndpointId`), and `data_dir`.
   - Running `dsot init` on an already-initialized `data_dir` is idempotent (reports existing IDs without overwriting `device.key` or `library_id`).
2. **Consistent Output & Usability:**
   - Support a global `--json` flag (or clean table/human output by default + `--json` for scripting and reliable CLI integration assertions!).
   - All entity commands accept internal `EntityId` UUIDs and optional `--mbid <UUID>` where applicable.
   - `dsot inbox list` supports `--status pending|resolved|failed|all` (default `pending`).
   - `dsot search <query>` queries FTS5 across artists, release groups, releases, recordings, tracks, and inbox items, grouping results cleanly by type.
3. **Clear Error Messages:**
   - If `data_dir` is locked by another process (e.g., `dsot serve`), print a helpful error explaining that another DSOT instance owns `data_dir`.

## Acceptance Criteria & Edge Cases

- [ ] End-to-end CLI test initializes a fresh `--data-dir`, adds an artist + alias + release group + release + recording + track + inbox item, searches them via `dsot search`, resolves the inbox item, soft-deletes an entity, and confirms deleted items disappear from `list` and `search`.
- [ ] `dsot init` is idempotent when run twice on the same `--data-dir`.
- [ ] Invalid UUID arguments fail cleanly with non-zero exit code and readable error message.
- [ ] `--json` outputs valid JSON for list/show/search commands.

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p dsot-cli -- --help
```
