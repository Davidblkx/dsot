# Task 004: Single-SQLite Storage Bootstrap, `sync_cells`, and Incremental `sync_merkle`

- **Milestone Index:** [m1/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 001: Milestone 1 Foundation](../../plans/001-milestone-1-foundation.md) (Phase 3.2)
- **ADRs:** [ADR 001: Single-SQLite Storage, Cell-Level LWW Sync, and Schema Evolution](../../../docs/adr/001-sync-and-schema-evolution.md), [ADR 003: Runtime & Node Topology](../../../docs/adr/003-runtime-and-node-topology.md)
- **Depends On:** Task 003

## Goal

Set up single-SQLite storage via `rusqlite` (`bundled`), enforce the single-owner `data_dir` lockfile, create the `meta`, `sync_cells`, and `sync_merkle` tables with migrations, and implement atomic cell writes + incremental `O(depth)` Merkle trie maintenance.

## Scope

### Files / Modules to Create or Modify
- `Cargo.toml` — add `rusqlite = { version = "0.32", features = ["bundled"] }` (or latest compatible `rusqlite` with `bundled`) and `fs2` (or `std::fs::File::try_lock` if available in Rust 1.101 std!) to `[workspace.dependencies]`.
- `crates/core/Cargo.toml` — add `rusqlite`.
- `crates/core/src/error.rs` — add `Storage` (`rusqlite::Error`), `DataDirLocked`, and migration error variants.
- `crates/core/src/storage/mod.rs` — `DsotStore` (owns `rusqlite::Connection`, `HlcClock`, `library_id`, `schema_epoch`, and optional `DataDirLock`).
- `crates/core/src/storage/lock.rs` — `DataDirLock` acquiring an exclusive non-blocking OS file lock on `<data_dir>/dsot.lock` (released on drop).
- `crates/core/src/storage/migrations.rs` — idempotent SQL migration runner tracked in `meta` table (v1 creates `meta`, `sync_cells`, `sync_merkle`).
- `crates/core/src/storage/merkle.rs` — `MerkleTrie` SQLite helpers (`update_cell_hash`, `root_hash`, `get_children(prefix)`, `list_cells_for_prefix`, `rebuild_merkle_from_cells`).

### Explicit Non-Goals
- Do **not** implement domain projection tables (`artists`, `releases`, etc.) or FTS5 yet (Task 005).
- Do **not** implement the sync wire protocol or Iroh transport yet (Tasks 006–007).

## Design Requirements

1. **SQLite Initialization:**
   - Support both on-disk (`DsotStore::open(data_dir, node_id)`) and in-memory (`DsotStore::open_in_memory(library_id, node_id)`) for fast unit tests.
   - Configure pragmas: `journal_mode = WAL` (on-disk), `synchronous = NORMAL`, `temp_store = MEMORY`, `busy_timeout = 5000`.
   - `meta` table stores `key TEXT PRIMARY KEY, value TEXT NOT NULL` (`schema_migration_version`, `library_id`, `schema_epoch = "1"`, `last_hlc`).
2. **Single-Owner `data_dir` Lock (`DataDirLock`):**
   - Opening a `data_dir` acquires an exclusive non-blocking lock on `<data_dir>/dsot.lock`.
   - A second concurrent open on the same `data_dir` returns `Err(DsotError::DataDirLocked { path })`.
   - Dropping `DsotStore` releases the lock cleanly.
3. **`sync_cells` & `sync_merkle` Tables (`STRICT`):**
   ```sql
   CREATE TABLE sync_cells (
       table_name  TEXT NOT NULL,
       row_id      BLOB NOT NULL,
       col_name    TEXT NOT NULL,
       value       BLOB NOT NULL,
       hlc         TEXT NOT NULL,
       PRIMARY KEY (table_name, row_id, col_name)
   ) STRICT;
   CREATE INDEX idx_sync_cells_hlc ON sync_cells (hlc);

   CREATE TABLE sync_merkle (
       prefix TEXT PRIMARY KEY,
       hash   BLOB NOT NULL
   ) STRICT;
   ```
4. **Incremental Merkle Trie (`sync_merkle`):**
   - Keyed by HLC timestamp prefix at fixed granularity (e.g., 12-char UTC minute key `YYYYMMDDHHMM` or hex timestamp prefix with branching depth 6–8, where `""` is the root node).
   - Each node's 32-byte hash is the byte-wise `XOR` of all `SyncCell::cell_hash()` values under that prefix.
   - When a cell `(t, r, c)` is inserted: `XOR` `new_hash` into every ancestor prefix of `new_hlc` (including root `""`).
   - When an existing cell `(t, r, c)` is overwritten (because `incoming.hlc > stored.hlc`): `XOR` out `old_hash` along `old_hlc`'s prefixes AND `XOR` in `new_hash` along `new_hlc`'s prefixes—all inside the **same SQLite transaction**.
   - Deleting a node whose hash becomes `[0u8; 32]` (all zeros) removes the empty bucket row so `root_hash` and child lists stay canonical!
5. **Atomic Cell Application API:**
   - `apply_cells_in_tx(tx, cells: &[SyncCell]) -> Result<Vec<AffectedRow>>`:
     - Applies LWW rule (`incoming.hlc > stored.hlc`; equal or older HLC is a no-op).
     - Updates `sync_cells` and `sync_merkle` atomically.
     - Returns the deduplicated list of `(table_name, row_id)` pairs that actually changed (for Task 005's projectors).

## Acceptance Criteria & Edge Cases

- [ ] Two `DsotStore::open` calls on the same `data_dir` fail the second call with `DataDirLocked`; after dropping the first, opening succeeds.
- [ ] Applying the same set of `SyncCell`s in **any** permutation produces the exact same `sync_cells` rows and the exact same 32-byte `root_hash()`.
- [ ] Overwriting a cell with a newer HLC updates `sync_merkle` so `root_hash()` equals `rebuild_merkle_from_cells()` (verified explicitly in tests!).
- [ ] Applying an older or equal HLC cell is a strict no-op (does not alter `sync_cells` or `sync_merkle`).
- [ ] `last_hlc` persists across closing and reopening an on-disk `DsotStore`.

## Verification

```bash
cargo test -p dsot-core storage::
cargo clippy --workspace --all-targets -- -D warnings
```
