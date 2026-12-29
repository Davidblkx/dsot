# Task 005: Domain Tables, Selective FTS5, Table Projectors, and `LibraryService`

- **Milestone Index:** [m1/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 001: Milestone 1 Foundation](../../plans/001-milestone-1-foundation.md) (Phase 3.2)
- **ADRs:** [ADR 001: Single-SQLite Storage, Cell-Level LWW Sync, and Schema Evolution](../../../docs/adr/001-sync-and-schema-evolution.md), [ADR 003: Runtime & Node Topology](../../../docs/adr/003-runtime-and-node-topology.md)
- **Depends On:** Tasks 002, 004

## Goal

Add the Milestone 1 domain projection tables, selective FTS5 virtual tables + triggers, explicit (non-macro) table projectors with unknown table/column tolerance and post-upgrade `reproject`, and the typed `LibraryService` facade in `dsot-core`.

## Scope

### Files / Modules to Create or Modify
- `crates/core/src/storage/migrations.rs` — add migration v2 creating domain tables (`artists`, `artist_aliases`, `release_groups`, `releases`, `recordings`, `tracks`, `inbox_items`, `paired_devices`) and FTS5 tables + triggers **only** where full-text search is meaningful (`artists_fts`, `release_groups_fts`, `releases_fts`, `recordings_fts`, `tracks_fts`, `inbox_items_fts`).
- `crates/core/src/storage/projector.rs` — `TableProjector` trait / `ProjectorRegistry` mapping `table_name` → explicit projector functions, plus `project_affected_rows(tx, affected)` and `reproject_table(tx, table_name)` / `reproject_all(tx)`.
- `crates/core/src/storage/library.rs` — `LibraryService` exposing clean CRUD, soft-delete (`_deleted = 1`), and FTS5 search APIs for all Milestone 1 entities.
- `crates/core/src/storage/mod.rs` — wire `ProjectorRegistry` into `DsotStore` writes and remote cell application.

### Explicit Non-Goals
- Do **not** use proc-macros (`#[derive(SyncEntity)]`) or `linkme::distributed_slice`.
- Do **not** create dummy FTS5 tables for `artist_aliases` or `paired_devices`.
- Do **not** add hard SQLite `FOREIGN KEY` constraints that would fail on out-of-order sync batches (soft references only per ADR 001).

## Design Requirements

1. **Explicit Table Projectors:**
   - Given `(tx, table_name, row_id)`, read all rows from `sync_cells WHERE table_name = ? AND row_id = ?` into a `HashMap<String, CellValue>`.
   - If `table_name` is unknown to `ProjectorRegistry`: **do not error**—simply return `Ok(())` while leaving the raw cells untouched in `sync_cells` and `sync_merkle` (critical for mixed-version sync!).
   - Inside a known table projector, ignore any unknown `col_name` keys without erroring.
   - If required columns for a brand-new row haven't all arrived yet in a partial sync batch, skip materializing the row (log trace) without failing—once the remaining cells arrive, the row materializes cleanly.
   - Always project `_deleted` (`Int(1)` → `deleted = 1`, else `0`).
2. **Atomic Local Writes via `LibraryService`:**
   - Every create/update/soft-delete mints HLCs from `DsotStore`'s clock, writes `SyncCell`s to `sync_cells` + `sync_merkle`, and runs the table projector inside **one SQLite transaction**.
   - Soft-deleting (`delete_artist(id)`, etc.) emits only the `_deleted = Int(1)` cell (preserving existing columns and tombstone permanently).
   - Queries exclude `deleted = 1` by default (with optional `include_deleted` helper for tests/diagnostics).
3. **FTS5 Search:**
   - SQLite `AFTER INSERT`, `AFTER UPDATE`, `AFTER DELETE` triggers keep FTS5 tables in sync automatically.
   - Soft-deleted rows (`deleted = 1`) must not appear in `LibraryService::search(query)` results.
4. **Post-Upgrade Re-Projection:**
   - `reproject_table(tx, table_name)` iterates all distinct `row_id`s in `sync_cells` for `table_name` and runs that table's projector, enabling clean materialization of cells synced while running an older binary.

## Acceptance Criteria & Edge Cases

- [ ] CRUD + soft-delete works atomically for all 8 Milestone 1 entities (`Artist`, `ArtistAlias`, `ReleaseGroup`, `Release`, `Recording`, `Track`, `InboxItem`, `PairedDevice`).
- [ ] FTS5 search finds artists, release groups, releases, recordings, tracks, and inbox items by partial/prefix queries, and stops returning them once soft-deleted.
- [ ] Applying remote cells for an **unknown table** (e.g., `"future_labels"`) or an **unknown column** (e.g., `artists.country`) succeeds with zero errors, persists them in `sync_cells` + `sync_merkle`, and projects all known columns of `artists` normally.
- [ ] Writing raw `artists` cells directly into `sync_cells` (simulating cells received before an upgrade) and calling `reproject_table(tx, "artists")` materializes the full rows and populates `artists_fts`.
- [ ] Concurrent-style cell updates to two different columns of the same `Artist` preserve both fields after projection.

## Verification

```bash
cargo test -p dsot-core storage::
cargo clippy --workspace --all-targets -- -D warnings
```
