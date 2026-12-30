# Task 001: Safe Replace-on-Join, Host Mesh Propagation & Smart Network Sync (`crates/core`)

- **Milestone Index:** [work/tasks/m12/index.md](./index.md)
- **Parent Plan:** [Plan 012: Milestone 12](../../plans/012-milestone-12-network-sync-and-dangling-files.md)
- **Resolves:** [work/bugs/sync.md](../../bugs/sync.md)

---

## Objective

Implement safe **replace-on-join** (`local_data_summary`, `replace_library`, ticket-preserving `App::pair(ticket, replace)`), automatic **host-side propagation** when a new device pairs (so a 3rd device `X` learns about `Z` without manual sync), and **smart `App::sync_network()`** (syncing with the freshest reachable peer first, then verifying remaining peers).

---

## Files & Modules in Scope

- `crates/core/src/storage/mod.rs` — Add `LocalDataSummary` (`artists`, `release_groups`, `releases`, `recordings`, `paired_devices`), `DsotStore::local_data_summary()`, and `DsotStore::replace_library(new_library_id: Uuid)` (atomic SQLite wipe of synced catalog + `sync_cells` + `sync_merkle` + FTS5 + `library_id` update + HLC reset; never touches disk files!).
- `crates/core/src/error.rs` & `crates/core/src/error/kind.rs` — Add `DsotError::LibraryNotEmpty { local: Uuid, remote: Uuid, summary: LocalDataSummary }` (mapped to `ErrorKind::Conflict` / HTTP `409`).
- `crates/core/src/network/pairing.rs` & `crates/core/src/network/node.rs` — Support `replace: bool` in `DsotNode::pair(&ticket, replace)`:
  - When `!replace` and `ticket.library_id != store.library_id()` and `!store.is_empty()`: return `DsotError::LibraryNotEmpty { ... }` **before** connecting/redeeming the ticket!
  - When `replace`: redeem the ticket with the host **first**; only after host accepts, call `store.replace_library(ticket.library_id)` and register the host.
- `crates/core/src/app/devices.rs` —
  - Update `App::pair(&self, ticket: &str, replace: bool) -> Result<PairReport>`.
  - Add `NetworkSyncReport` (`peers_synced`, `peers_unreachable`, `cells_sent`, `cells_received`, `outcomes: Vec<SyncOutcome>`).
  - Implement smart `App::sync_network(&self) -> Result<NetworkSyncReport>`: sort peers by `last_seen_ms DESC` (freshest first), sync with the first reachable peer sequentially to jump to the latest state, then verify remaining reachable peers (bounded concurrency) to pick up any unique offline edits.
  - Subscribe to `NodeEvent::Paired` (or after host accepts a pairing / sync) and spawn a background propagation task that syncs the host with its other online peers so `X` learns about `Z` automatically!
- `crates/core/tests/iroh_sync.rs` — Add 3-node mesh propagation test (`X`–`Y`–`Z`) and replace-on-join tests (proving ticket is NOT consumed on `replace: false`, and physical audio files on disk are NEVER deleted on `replace: true`).

### Explicit Non-Goals

- Do **not** add auto-sync timer/debounce yet (Task 002).
- Do **not** add dangling-file cleanup yet (Task 003).
- Do **not** break `/dsot/pair/1` or `/dsot/sync/1` wire compatibility with `v0.3.x`.

---

## Detailed Requirements

1. **`DsotStore::replace_library(new_library_id: Uuid)`:**
   - Runs inside a single SQLite transaction:
     - Clears `sync_cells`, `sync_merkle`, all synced domain tables (artists, artist_aliases, release_groups, releases, recordings, tracks, inbox_items, external_ids, audio_assets, file_locations, paired_devices), and rebuilds/clears FTS5 indexes.
     - Sets `library_id = new_library_id` in `_meta`, clears/resets `last_hlc` in `_meta` and `self.clock`.
     - Commits atomically.
   - Zero filesystem deletions!
2. **Host-Side Propagation on `Paired`:**
   - When `Y` accepts `Z`, `Y` propagates to its other peers (`X`, excluding `Z`) asynchronously in the background (with a small delay or right after `Z`'s first sync completes so `X` receives both `Z`'s `paired_devices` row and any metadata).
3. **Serialized Sync Guard:**
   - Prepare a shared `sync_lock: tokio::sync::Mutex<()>` on `App` so concurrent syncs (manual + propagation + future Task 002 auto-sync) serialize cleanly without racing.

---

## Acceptance Criteria

- [ ] 3-node test (`X`, `Y`, `Z`): pair `X`–`Y`, then pair `Z`–`Y`; `X` automatically lists `Z` in `paired_devices` without any manual sync on `X`.
- [ ] Replace-on-join test: `Z` has local artists + an audio file on disk; `pair(ticket, false)` fails with `LibraryNotEmpty` (with accurate counts) and leaves `Z`'s data intact AND the ticket still valid; `pair(ticket, true)` with the **same** ticket succeeds, syncs `Y`'s catalog, and leaves `Z`'s audio file untouched on disk!
- [ ] `pair(bad_ticket, true)` fails cleanly WITHOUT wiping `Z`'s local catalog!
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace` pass cleanly.

---

## Verification

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
