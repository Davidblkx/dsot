# Task 002: Structured Volume Organization (`organize_volume`)

- **Milestone Index:** [m3/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 003: Milestone 3 — Local File Management](../../plans/003-milestone-3-local-file-management.md) (Phase 2)
- **ADRs:** [ADR 004](../../../docs/adr/004-digital-files-and-storage-backends.md), [ADR 005](../../../docs/adr/005-local-file-import-organization-and-tagging.md)
- **Depends On:** Task 001

## Goal

Implement `organize_volume` in `crates/core/src/files/organize.rs` so users can restructure files inside any `managed` local volume to match updated catalog metadata or a changed `layout` template—supporting `--dry-run`, collision avoidance, zero re-hashing, and empty-directory cleanup.

## Scope

### Files / Modules to Create or Modify
- `crates/core/src/files/organize.rs` — `OrganizeOptions` (`dry_run: bool`), `PlannedMove` (`asset_id`, `from`, `to`), `OrganizeReport` (`moved`, `unchanged`, `removed_dirs`, `planned`, `errors`), and `organize_volume(storage, volume_name, options)`.
- `crates/core/src/files/mod.rs` — export `OrganizeOptions`, `PlannedMove`, `OrganizeReport`, `organize_volume`.
- `crates/core/tests/file_organize.rs` — offline tests covering dry-run, metadata-change moves, layout-change moves, collision disambiguation, empty-dir pruning, and `read_only`/`Unavailable` refusal.

### Explicit Non-Goals
- Do **not** modify audio file bytes or tags (no re-hashing!).
- Do **not** touch `read_only` volumes, `BlobCache`, or S3 backends.
- Do **not** delete the volume root directory or `.dsot-volume`.

## Design Requirements

1. **Safety Checks:**
   - Verify `volume_name` exists, `config.mode == StorageMode::Managed` (else `StorageReadOnly`), and `check_volume` is `Available` (else `StorageUnavailable`).
   - Before moving any file, verify the source file exists and its `(mtime_ms, byte_size)` still matches `local_files` (if missing or modified externally, record in `OrganizeReport::errors` and skip rather than clobbering!).
2. **Planning & Collision Handling:**
   - For each `local_files` entry in `volume_name`, look up its `AudioAsset` and render its desired `rel_path` using the volume's current `layout`.
   - If `desired == current.rel_path`, increment `unchanged`.
   - If `desired` is already occupied by a different file (either on disk or planned in this pass), disambiguate with ` [<blake3[..8]>]` before the extension (matching M2's convention!).
   - On `dry_run = true`: populate `report.planned` and touch neither disk nor SQLite.
3. **Atomic Move & SQLite Update:**
   - Create parent directories as needed.
   - Move file via `fs::rename` (handling case-only renames on case-insensitive filesystems by routing through a temporary sibling name when `from.eq_ignore_ascii_case(to)` and `from != to`).
   - Atomically replace the old `local_files(volume_name, old_rel_path)` row with `(volume_name, new_rel_path)` keeping the exact same `blake3`, `mtime_ms`, `byte_size` (zero re-hashing, zero `sync_cells` churn!).
4. **Empty Directory Cleanup:**
   - After moving files, walk old parent directories bottom-up (strictly inside `config.path`, never removing `config.path` itself) and remove any directory that is now completely empty, incrementing `removed_dirs`.

## Acceptance Criteria & Edge Cases

- [ ] `organize_volume` with `dry_run = true` reports exact `PlannedMove`s and leaves disk and SQLite untouched.
- [ ] Editing an artist/album name in `LibraryService` (or changing volume `layout` to include `{year}` / `{disc_prefix}`) and running `organize_volume` moves files to their new paths, updates `local_files`, leaves `DsotStore::root_hash()` unchanged, and removes empty old folders.
- [ ] Two files rendering to the same target path are disambiguated with ` [<hash8>]` with zero data loss.
- [ ] Calling `organize_volume` on a `read_only` volume fails with `StorageReadOnly`; calling on an unmounted volume fails with `StorageUnavailable`.

## Verification

```bash
cargo test -p dsot-core --test file_organize
cargo clippy --workspace --all-targets -- -D warnings
```
