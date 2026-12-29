# Task 003: HLC Clock, `NodeId`, and Canonical `CellValue` Codec

- **Milestone Index:** [m1/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 001: Milestone 1 Foundation](../../plans/001-milestone-1-foundation.md) (Phase 3.1)
- **ADRs:** [ADR 001: Single-SQLite Storage, Cell-Level LWW Sync, and Schema Evolution](../../../docs/adr/001-sync-and-schema-evolution.md)
- **Depends On:** None (can run in parallel with Tasks 001–002)

## Goal

Implement the pure, transport- and SQLite-independent synchronization primitives in `crates/core/src/sync/`: `NodeId`, `Hlc`, `HlcClock` (with clock-drift guard), `CellValue` (canonical tagged binary codec), and `SyncCell`.

## Scope

### Files / Modules to Create or Modify
- `Cargo.toml` — add `blake3 = "1"` and `chrono = { version = "0.4", features = ["serde"] }` to `[workspace.dependencies]` (only if needed for ISO-8601 UTC formatting in `Hlc`, or implement UTC formatting directly without extra deps).
- `crates/core/Cargo.toml` — add `blake3` (and `chrono` if used).
- `crates/core/src/error.rs` — add `SyncError` or sync error variants (`InvalidHlc`, `ClockDriftExceeded`, `ClockCounterOverflow`, `InvalidCellValue`, `InvalidNodeId`).
- `crates/core/src/sync/mod.rs` — re-export sync primitives.
- `crates/core/src/sync/node_id.rs` — `NodeId([u8; 8])` (16 lowercase hex chars, derivation helper `NodeId::from_public_key_bytes(&[u8])` using BLAKE3 first 8 bytes).
- `crates/core/src/sync/hlc.rs` — `Hlc`, `HlcClock`, `TimeSource` trait (injectable clock for deterministic offline unit tests!).
- `crates/core/src/sync/cell.rs` — `CellValue`, `SyncCell`, canonical binary encode/decode, and `SyncCell::cell_hash() -> [u8; 32]` (BLAKE3 over `table_name`, `row_id`, `col_name`, `hlc`, `value`).

### Explicit Non-Goals
- Do **not** add SQLite (`rusqlite`) or Iroh networking in this task.
- Do **not** implement the Merkle trie or sync protocol yet (Tasks 004 and 006).

## Design Requirements

1. **`NodeId`:**
   - Wraps `[u8; 8]`. Formats as 16 lowercase hex characters; parses from 16 hex chars (rejects wrong length or non-hex).
   - `NodeId::from_bytes_hashed(input: &[u8]) -> Self` hashes `input` with `blake3` and takes the first 8 bytes.
2. **`Hlc` & `HlcClock`:**
   - Fields: `ts_ms: u64`, `counter: u16`, `node_id: NodeId`.
   - Fixed-width lexicographically sortable string format:
     `YYYY-MM-DDTHH:MM:SS.mmmZ-CCCC-NNNNNNNNNNNNNNNN` (e.g., `2026-12-29T13:34:08.123Z-0000-0123456789abcdef`), where `CCCC` is 4 lowercase hex digits for `counter` and `NNNNNNNNNNNNNNNN` is 16 lowercase hex digits for `node_id`.
   - **Critical invariant:** `a.cmp(&b)` on `Hlc` MUST match `a.to_string().cmp(&b.to_string())` for all valid timestamps (years 1970–9999).
   - `HlcClock<T: TimeSource>`:
     - `DEFAULT_MAX_DRIFT_MS: u64 = 5 * 60 * 1000` (5 minutes).
     - `tick(&mut self) -> Result<Hlc>`: advances monotonically using `max(wall_ms, last.ts_ms)`. If `wall_ms > last.ts_ms`, resets `counter = 0`; else increments `counter` (error on `u16::MAX` overflow). Always stamps `self.node_id`.
     - `receive(&mut self, remote: &Hlc) -> Result<Hlc>`: rejects if `remote.ts_ms > wall_ms.saturating_add(self.max_drift_ms)` with `ClockDriftExceeded`; otherwise updates internal state to `max(wall_ms, last.ts_ms, remote.ts_ms)` and increments counter appropriately so subsequent `tick()` is strictly greater than both `last` and `remote`.
3. **`CellValue` Canonical Binary Codec:**
   - Variants: `Null`, `Int(i64)`, `Real(f64)`, `Text(String)`, `Blob(Vec<u8>)`.
   - Encoding:
     - `0x00` → `Null`
     - `0x01` + `i64::to_be_bytes()` → `Int`
     - `0x02` + canonical `f64::to_be_bytes()` → `Real` (`-0.0` normalized to `+0.0`; `NaN` rejected on encode/decode)
     - `0x03` + UTF-8 bytes → `Text`
     - `0x04` + raw bytes → `Blob`
   - Rejects empty slices, unknown tag bytes, wrong byte lengths for `Int`/`Real`, and invalid UTF-8 for `Text`.
4. **`SyncCell` & `cell_hash()`:**
   - Struct: `table_name: String`, `row_id: EntityId`, `col_name: String`, `value: CellValue`, `hlc: Hlc`.
   - `cell_hash(&self) -> [u8; 32]`: length-prefixed BLAKE3 hash of `(table_name, row_id, col_name, hlc_str, encoded_value)` so field boundaries are unambiguous.

## Acceptance Criteria & Edge Cases

- [ ] `Hlc` string ordering strictly equals struct `Ord` ordering across different timestamps, counters, and node IDs.
- [ ] `HlcClock::tick()` is strictly monotonic even when the injected `TimeSource` goes backwards or stays frozen.
- [ ] `HlcClock::receive()` advances past a valid slightly-ahead remote clock (e.g., +10s) and rejects a remote clock beyond `max_drift_ms` (e.g., +10m) with `ClockDriftExceeded`.
- [ ] `CellValue` round-trips all 5 variants, normalizes `-0.0` to `+0.0`, rejects `NaN`, and rejects truncated/corrupted byte slices.
- [ ] `SyncCell::cell_hash()` is deterministic and changes if any field (including `value` or `hlc`) changes.

## Verification

```bash
cargo test -p dsot-core sync::
cargo clippy --workspace --all-targets -- -D warnings
```
