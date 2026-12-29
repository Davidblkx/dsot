# Task 006: Transport-Agnostic Sync Protocol V1 & Schema-Evolution Test Suite

- **Milestone Index:** [m1/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 001: Milestone 1 Foundation](../../plans/001-milestone-1-foundation.md) (Phase 3.3 & Test Matrix)
- **ADRs:** [ADR 001: Single-SQLite Storage, Cell-Level LWW Sync, and Schema Evolution](../../../docs/adr/001-sync-and-schema-evolution.md)
- **Depends On:** Tasks 003, 004, 005

## Goal

Implement the transport-agnostic bidirectional sync protocol V1 (`SyncChannel`, `SyncMessage`, `SyncSession`) in `crates/core/src/sync/` using Merkle trie diffing, paginated cell exchange, HLC drift enforcement, and `schema_epoch` gating—proven with a thorough in-memory multi-peer and mixed-version schema-evolution test suite.

## Scope

### Files / Modules to Create or Modify
- `crates/core/src/sync/protocol.rs` — `PROTOCOL_VERSION = 1`, `SCHEMA_EPOCH = 1`, `SyncMessage`, `SyncProtocolError`, `SyncChannel` trait, `SyncStats` (`cells_sent`, `cells_received`, `rounds`).
- `crates/core/src/sync/session.rs` — `SyncSession::initiate` and `SyncSession::accept` driving Merkle diff walk, bidirectional cell exchange, atomic application via `DsotStore`, and root-hash verification.
- `crates/core/src/sync/mod.rs` — re-export protocol and session types.
- `crates/core/tests/sync_integration.rs` — in-memory multi-peer test suite (using `tokio::sync::mpsc` pair implementing `SyncChannel`) covering all convergence and schema-evolution scenarios.

### Explicit Non-Goals
- Do **not** depend on `iroh` inside `crates/core/src/sync/` (Iroh adapter is Task 007).
- Do **not** implement CLI commands yet (Tasks 008–010).

## Design Requirements

1. **`SyncChannel` Trait (Transport-Agnostic):**
   ```rust
   pub trait SyncChannel: Send {
       fn send(&mut self, msg: SyncMessage) -> impl Future<Output = Result<()>> + Send;
       fn recv(&mut self) -> impl Future<Output = Result<SyncMessage>> + Send;
   }
   ```
2. **Protocol V1 Messages (`Serialize, Deserialize` with named fields):**
   - `Hello { library_id: Uuid, protocol_version: u16, schema_epoch: u16, device_id: NodeId, root_hash: [u8; 32] }`
   - `MerkleReq { prefixes: Vec<String> }`
   - `MerkleRes { nodes: Vec<(String, Vec<(String, [u8; 32])>)> }` (child prefix hashes for each requested prefix)
   - `CellsReq { prefixes: Vec<String>, cursor: Option<String>, limit: u32 }`
   - `CellsBatch { cells: Vec<SyncCell>, has_more: bool }`
   - `Verify { root_hash: [u8; 32] }`
   - `Done`
   - `Error(SyncProtocolError)` where `SyncProtocolError` includes:
     - `LibraryMismatch { local: Uuid, remote: Uuid }`
     - `IncompatibleProtocolVersion { local: u16, remote: u16 }`
     - `IncompatibleSchemaEpoch { local: u16, remote: u16 }`
     - `ClockDriftExceeded`
     - `Internal(String)`
3. **Handshake & Reconciliation Flow:**
   - Initiator sends `Hello`; acceptor validates `library_id`, `protocol_version`, `schema_epoch`. On mismatch, sends `Error(...)` and returns an error locally.
   - Acceptor replies with `Hello` (containing its `root_hash`). If `local.root_hash == remote.root_hash`, immediately finish with `Done` (1 round-trip!).
   - Otherwise, walk `sync_merkle` starting from root `""`, descending **only** prefixes where hashes differ (or empty/missing on one side), down to leaf buckets.
   - Exchange cells for differing leaf prefixes in paginated batches (default batch size e.g. 500).
   - For every received cell, validate via `HlcClock::receive(&cell.hlc)` (enforcing `MAX_CLOCK_DRIFT`) before applying the batch atomically to `sync_cells`, `sync_merkle`, and affected domain tables.
   - Exchange `Verify { root_hash }` after reconciliation; if both match, finish with `Done` and return `SyncStats`.

## Acceptance Criteria & Edge Cases (Automated Integration Tests)

- [ ] **Already in sync:** Two identical stores finish in 1 round-trip with `cells_sent == 0, cells_received == 0`.
- [ ] **Empty bootstrap:** Empty Peer B syncs from populated Peer A (including multi-batch pagination with small batch size) and converges to identical domain rows and `root_hash`.
- [ ] **Concurrent non-conflicting edits:** Peer A updates `artist.sort_name`, Peer B updates `artist.mbid` offline → both fields persist on both peers after sync.
- [ ] **Concurrent conflicting edits:** Peer A and Peer B edit `artist.name` offline → both converge deterministically to the higher HLC.
- [ ] **Concurrent set additions:** Peer A adds `ArtistAlias("Floyd")`, Peer B adds `ArtistAlias("The Pink Floyd")` → both aliases exist on both peers.
- [ ] **Tombstone non-resurrection:** Peer A soft-deletes an artist (`_deleted = 1`); Peer B with older cells syncs → artist stays deleted on both peers.
- [ ] **Clock drift guard:** Peer injecting a cell with HLC +1 hour in the future fails sync with `ClockDriftExceeded` and does not apply the poisoned cell.
- [ ] **Mixed-version additive sync & relay:**
  - Peer A writes an `Artist` plus an extra unknown column (`artists.country = "UK"`) and an unknown table (`labels.name = "Harvest"`).
  - Peer B (standard v1 projectors only) syncs with A → succeeds, converges to **exact same `root_hash`**, stores unknown cells verbatim in `sync_cells`.
  - Peer C (empty) syncs **only** with Peer B → receives all cells including `artists.country` and `labels.name` intact.
  - Peer B upgrades (registers a projector for the new column/table) and runs `reproject` → rows materialize cleanly from `sync_cells` without re-syncing.
- [ ] **Breaking `schema_epoch` gate:** Peer with `schema_epoch = 2` syncing with `schema_epoch = 1` cleanly fails with `IncompatibleSchemaEpoch { local: 1, remote: 2 }`.

## Verification

```bash
cargo test -p dsot-core --test sync_integration
cargo clippy --workspace --all-targets -- -D warnings
```
