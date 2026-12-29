# ADR 001: Single-SQLite Storage, Cell-Level LWW Sync, and Schema Evolution

- **Status:** Accepted
- **Date:** 2026-12-29

## Context

DSOT is a local-first, single-owner, multi-device music manager where every device holds full library metadata locally and syncs opportunistically peer-to-peer over Iroh (including an optional always-on home node).

In the previous iteration (`main`), metadata persistence and synchronization split across two embedded databases—SQLite (`sqlx`) for queryable tables and FTS5, plus `redb` for an append-only operation journal—coupled with a `#[derive(SyncEntity)]` proc-macro and `linkme` global registry. That design created several long-term liabilities:

1. **Dual-write hazard:** Committing SQLite and `redb` in separate transactions risks silent state divergence on crash.
2. **Brittle schema evolution:** `SyncOperation::Create(Vec<u8>)` serialized whole Rust structs with positional MessagePack, breaking replay when fields are added, reordered, or removed.
3. **Unbounded journal & O(N) sync diff:** Sync exchanged the full list of all historical journal keys, had no compaction, and replayed from the earliest out-of-order UUIDv7 (vulnerable to cross-device wall-clock skew).
4. **Mixed-version fragility:** Upgrading one device (e.g., desktop) before another (e.g., NAS or phone) is a normal occurrence and must not break sync or drop new fields.
5. **Macro & schema tax:** Mandatory FTS5 dummy tables existed solely so generated repository methods would compile.

We also explicitly do **not** require full edit-history auditing or time-travel undo—only reliable convergence, smooth mixed-version schema evolution, and low-overhead incremental sync.

## Decision

### 1. Single SQLite Database via `rusqlite` (`bundled`)

All local library state lives in **one SQLite database** (WAL mode, `STRICT` tables), accessed via `rusqlite` with the `bundled` feature (compiling SQLite + FTS5 directly into the binary for identical behavior across Linux, macOS, Windows, NAS, and future Android/FFI builds):

- **Sync source of truth (`sync_cells`):** Stores the latest winning value and Hybrid Logical Clock (`hlc`) for every `(table_name, row_id, col_name)` cell.
- **Incremental diff index (`sync_merkle`):** Prefix trie over HLC timestamp buckets maintained incrementally inside the same transaction as `sync_cells`.
- **Materialized domain tables + FTS5:** Regular SQLite tables (`artists`, `release_groups`, `releases`, `recordings`, `tracks`, `inbox_items`, …) with FTS5 virtual tables and triggers **only** on tables that need full-text search.

Every local mutation and every incoming sync batch updates `sync_cells`, `sync_merkle`, domain tables, and FTS5 in **one atomic SQLite transaction**.

### 2. Cell-Level LWW-CRDT Data Model

Instead of coarse struct-level `Create`/`Update` blobs, the unit of replication is a single field cell:

```sql
CREATE TABLE sync_cells (
    table_name  TEXT NOT NULL,
    row_id      BLOB NOT NULL,       -- 16-byte EntityId (UUIDv7)
    col_name    TEXT NOT NULL,       -- column name, or '_deleted'
    value       BLOB NOT NULL,       -- canonical tagged scalar (Null|Int|Real|Text|Blob)
    hlc         TEXT NOT NULL,       -- fixed-width sortable HLC string
    PRIMARY KEY (table_name, row_id, col_name)
) STRICT;

CREATE INDEX idx_sync_cells_hlc ON sync_cells (hlc);
```

- **Canonical `CellValue` encoding:** A 1-byte tag (`0=Null`, `1=Int(i64 BE)`, `2=Real(f64 BE, canonicalized)`, `3=Text(UTF-8)`, `4=Blob`) so values are byte-identical on disk, on the wire, and across Rust versions.
- **Conflict resolution (LWW):** Incoming cell wins iff `incoming.hlc > stored.hlc` (commutative and idempotent—order of arrival does not affect final state).
- **Permanent tombstones:** Deletions write `col_name = '_deleted'`, `value = Int(1)` with a fresh HLC. Tombstones are retained permanently in v1 to guarantee deleted entities never resurrect when long-offline devices reconnect.
- **Built-in compaction:** Overwriting a field replaces the single row in `sync_cells`; sync storage stays proportional to *current library size*, not lifetime edit count.

### 3. Hybrid Logical Clock (`Hlc`) with Drift Guard

- Fixed-width lexicographically sortable UTC string:
  `<YYYY-MM-DDTHH:MM:SS.mmmZ>-<4-hex-counter>-<16-hex-node-id>`
  where `node_id` is an 8-byte deterministic device identifier derived from the device's Iroh public key (`EndpointId`).
- Ordering compares `(ts_ms, counter, node_id)` deterministically.
- **Clock-drift guard:** Incoming remote HLCs further ahead of local wall clock than `MAX_CLOCK_DRIFT` (default: 5 minutes) are rejected so a misconfigured system clock cannot poison LWW timestamps across the library.

### 4. Mixed-Version Compatibility & Schema Evolution

The transport-agnostic sync handshake carries:

```rust
Hello {
    library_id: Uuid,
    protocol_version: u16, // wire & diff protocol version (starts at 1)
    schema_epoch: u16,     // major breaking schema epoch (starts at 1)
    device_id: NodeId,
    root_hash: [u8; 32],
}
```

- **Additive / minor evolution (same `schema_epoch` — mixed versions sync freely):**
  - **New table or new column:** Older binaries store cells for unknown `table_name` or `col_name` verbatim in `sync_cells` and include them in `sync_merkle`, skipping only local domain-table projection. Older and newer peers converge to the exact same `root_hash`, and an older device (e.g., a NAS) relays newer-version fields to other newer devices without data loss.
  - **Post-upgrade materialization:** When an older binary upgrades, its SQLite schema migration adds the new table/column and runs a deterministic `reproject` pass over `sync_cells` inside the migration transaction.
  - **Dropped / deprecated column:** Newer binaries stop projecting it; historical cells are harmlessly ignored.
  - **Column rename / value format change:** Handled via explicit column-level projection aliases/upcasters or expand-and-contract migrations.
- **Breaking structural evolution (new `schema_epoch`):**
  - When a breaking change cannot be safely relayed by older binaries, bump `schema_epoch`. On `Hello`, peers with mismatched `schema_epoch` cleanly refuse sync with `SyncError::IncompatibleSchemaEpoch { local, remote }` until upgraded.

### 5. Transport-Agnostic Sync Protocol (V1) & Merkle Diff

Sync reconciliation lives in `dsot-core::sync` behind a transport-agnostic trait (no Iroh types inside `sync`), allowing deterministic in-memory multi-peer testing:

1. `Hello` exchanges `library_id`, `protocol_version`, `schema_epoch`, `device_id`, and `root_hash`. Matching `root_hash` finishes in 1 round-trip.
2. Peers walk `sync_merkle` along **only differing HLC timestamp prefixes** to pinpoint divergent buckets (or stream all cells when bootstrapping an empty device).
3. Peers exchange differing cells in paginated batches; each received batch is applied atomically into `sync_cells`, `sync_merkle`, and affected domain table rows.
4. Peers re-verify `root_hash` and finish.

### 6. Domain Modeling Rules

To keep cell-level LWW clean and conflict-free:
- **Explicit table projectors** in `dsot-core` (no opaque `#[derive(SyncEntity)]` proc-macros or `linkme` registries).
- **Child rows for multi-valued sets** (e.g., `artist_aliases`, tags) rather than JSON array columns so concurrent additions merge instead of clobbering.
- **Fractional indexing** (lexicographic strings) for user-reordered lists (e.g., future playlists).
- **Soft references** (no hard SQLite `FOREIGN KEY` constraints blocking out-of-order batch application).

## Consequences

### Positive
- Eliminates dual-DB crash divergence (`redb` removed).
- Mixed-version devices sync seamlessly across additive schema changes with zero data loss during relay.
- Sync storage and diff bandwidth stay bounded without needing a separate journal-compaction or snapshot protocol.
- Out-of-order cell arrival and concurrent edits to different fields of the same entity merge cleanly without rollback/replay bugs.
- Zero host `libsqlite3` setup friction thanks to `rusqlite` `bundled`.

### Negative / Trade-offs
- No built-in time-travel undo or full historical audit log (only current winning values and tombstones).
- Developers must follow the modeling rules (child tables for concurrent sets, fractional keys for ordered lists, soft FKs).
- Permanent tombstones accumulate slowly over time (negligible for personal music libraries; safe to revisit with epoch-based GC only if ever needed).
