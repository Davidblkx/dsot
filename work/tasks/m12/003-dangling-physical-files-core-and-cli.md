# Task 003: Dangling Physical Files Cleanup (`crates/core`) & CLI Updates (`apps/cli`)

- **Milestone Index:** [work/tasks/m12/index.md](./index.md)
- **Parent Plan:** [Plan 012: Milestone 12](../../plans/012-milestone-12-network-sync-and-dangling-files.md)
- **Depends On:** [Task 001](./001-replace-on-join-and-network-sync.md)

---

## Objective

Implement the safe **dangling physical files** scanner & deleter in `crates/core/src/files/dangling.rs` (`App::{find_dangling_files, delete_dangling_files}`, strictly limited to `managed` local volumes) and update `apps/cli` with `dsot device pair --replace`, smart `dsot sync`, and `dsot file dangling [--volume <NAME>] [--delete]`.

---

## Files & Modules in Scope

- `crates/core/src/files/dangling.rs` *(new)* & `crates/core/src/files/mod.rs` — `DanglingFile`, `DanglingFilesReport`, `DanglingFileRef`, `DeleteDanglingReport`, `find_dangling_files`, and `delete_dangling_files`.
- `crates/core/src/app/storage.rs` — Expose `App::find_dangling_files(volume: Option<String>)` and `App::delete_dangling_files(targets: Vec<DanglingFileRef>)`.
- `apps/cli/src/commands/device.rs` — Add `--replace` flag to `dsot device pair <TICKET>` and print a clear actionable message when `LibraryNotEmpty` is returned.
- `apps/cli/src/commands/sync.rs` — Use `App::sync_network()` when no specific target is passed.
- `apps/cli/src/commands/file/` — Add `dsot file dangling [--volume <NAME>] [--delete]` (dry-run list by default; `--delete` removes the listed dangling files and prints freed bytes).
- `crates/core/tests/` & `apps/cli/tests/` — Offline tests covering dangling-file detection, `read_only` protection, path-traversal rejection, empty parent dir pruning, and CLI flags.

### Explicit Non-Goals

- Do **not** touch `read_only` local volumes or S3 buckets—if the user explicitly passes `--volume <read_only_name>`, return a clear `InvalidInput` error explaining dangling cleanup only applies to `managed` local volumes.
- Do **not** wire HTTP/Desktop/FFI endpoints yet (Task 004).

---

## Detailed Requirements

1. **`find_dangling_files`:**
   - Iterates all `managed` local volumes (or the single requested `managed` local volume).
   - Skips unavailable/offline volumes cleanly (reporting them or skipping without error when scanning all volumes).
   - Walks each volume root, skipping hidden files/dirs (starting with `.`) and DSOT's volume marker file, checking audio files (using the same audio extension list as `scanner`).
   - Compares each file's normalized relative path against active (`deleted = 0`) `file_locations` for `(own_endpoint_id, volume_name)`.
   - Returns sorted `DanglingFile { volume, relative_path, size_bytes }` + `total_bytes`.
2. **`delete_dangling_files`:**
   - For each requested `DanglingFileRef { volume, relative_path }`:
     - Verify `volume` is a configured `managed` local volume.
     - Reject any `relative_path` with `..`, root/prefix components, or symlink escaping the volume root.
     - Re-verify in SQLite that `(own_endpoint_id, volume, relative_path)` is *still* not referenced by any active `file_locations` row!
     - Remove the file and prune any newly empty parent directories up to (never including!) the volume root.
   - Returns `DeleteDanglingReport { deleted_count, freed_bytes, skipped: Vec<String> }`.

---

## Acceptance Criteria

- [ ] `find_dangling_files` finds unreferenced audio files in `managed` local volumes, ignores referenced files, ignores `.dsot-volume`, and never touches `read_only` volumes.
- [ ] `delete_dangling_files` deletes confirmed dangling files, prunes empty parent directories without removing the volume root, refuses `..` traversal, and refuses to delete a file that is referenced in SQLite.
- [ ] `dsot device pair <TICKET> --replace` and `dsot file dangling [--delete]` work cleanly in CLI tests (including `--json`).
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace` pass cleanly.

---

## Verification

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
