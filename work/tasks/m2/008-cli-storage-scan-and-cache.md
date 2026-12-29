# Task 008: CLI Storage Status/Remap & Local File/Cache Commands (`dsot storage`, `dsot file`)

- **Milestone Index:** [m2/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 002: Milestone 2 — Digital Files](../../plans/002-milestone-2-files.md) (Phase 7)
- **ADRs:** [ADR 002](../../../docs/adr/002-configuration.md), [ADR 004](../../../docs/adr/004-digital-files-and-storage-backends.md)
- **Depends On:** Tasks 003, 004

## Goal

Expose local storage inspection/remapping (`dsot storage status`, `dsot storage remap`) and local digital file/cache commands (`dsot file scan`, `list`, `show`, `pin`, `unpin`, `cache status`, `cache prune`) in `dsot-cli`, with both human-readable and `--json` output.

## Scope

### Files / Modules to Create or Modify
- `apps/cli/src/commands/storage.rs` — `dsot storage status` (lists all configured local volumes, blob cache, peer transport, and S3 backends with `priority`, `mode`, and live `StorageHealth`) and `dsot storage remap <VOLUME> <NEW_PATH>` (calls `remap_local_volume` to update `config.toml` preserving comments).
- `apps/cli/src/commands/file/` (directory module to stay well under 300 lines per file!):
  - `mod.rs` — `FileArgs` / `FileCommand` dispatch.
  - `scan.rs` — `dsot file scan [VOLUME...] [--force-prune]`.
  - `query.rs` — `dsot file list [--recording <ID>] [--local-only] [--pinned]` and `dsot file show <ASSET_ID>`.
  - `cache.rs` — `dsot file pin <ASSET_ID>` (local pin; Task 009 adds remote auto-fetch), `dsot file unpin <ASSET_ID>`, `dsot file cache status`, `dsot file cache prune [--max-bytes <N>]`.
- `apps/cli/src/commands/mod.rs` & `apps/cli/src/main.rs` — register `storage` and `file` subcommands.
- `apps/cli/tests/cli_files.rs` — end-to-end CLI tests covering `storage status`, `storage remap` (including verifying preserved comments in `config.toml` and zero re-hash!), `file scan`, `list`, `show`, `pin`, `unpin`, and `cache status/prune`.

### Explicit Non-Goals
- Do **not** implement `dsot file fetch`, `upload`, `remove-copy`, or `sync-to` yet (Task 009).
- Do **not** put scanning, layout, or eviction business logic inside `apps/cli/`; call `dsot-core::files` only.

## Design Requirements

1. **`dsot storage status`:**
   - Displays all storage sources sorted by `priority` (local volumes, `_cache`, `peers`, S3 backends), showing name, kind, priority, mode, and `available` vs `unavailable (<reason>)`.
2. **`dsot storage remap <VOLUME> <NEW_PATH>`:**
   - Targets `--config` path if passed, else default OS config path (errors clearly if no config file exists yet, suggesting `dsot config init`).
   - Preserves all TOML comments and confirms the remapped volume passes `health()`.
3. **`dsot file` Formatting:**
   - Support global `--json` on every subcommand.
   - Human output formats durations (`3:45`), byte sizes (`12.4 MiB`), and bitrates (`940 kbps`) cleanly.

## Acceptance Criteria & Edge Cases

- [ ] CLI test verifies `init` → `storage status --json` → `file scan` → `file list --json` → `file show <id> --json` → `file pin <id>` → `file cache status --json` → `file cache prune --max-bytes 0 --json` → `file unpin <id>`.
- [ ] CLI test moves a scanned temp volume directory to a new path, runs `dsot storage remap <vol> <new_path>`, verifies `config.toml` comments survived, and verifies `dsot file show` + `dsot file scan` reports `unchanged` with zero re-hashing!
- [ ] `dsot file list --local-only` and `--pinned` filter accurately.

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p dsot-cli -- storage --help
cargo run -p dsot-cli -- file --help
```
