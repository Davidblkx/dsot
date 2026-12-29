# Task 005: Peer-to-Peer Blob Transfer via `iroh-blobs`

- **Milestone Index:** [m2/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 002: Milestone 2 — Digital Files](../../plans/002-milestone-2-files.md) (Phase 5)
- **ADRs:** [ADR 003](../../../docs/adr/003-runtime-and-node-topology.md), [ADR 004](../../../docs/adr/004-digital-files-and-storage-backends.md)
- **Depends On:** Task 004

## Goal

Add verified BLAKE3 content-addressed peer-to-peer blob serving and fetching onto `DsotNode`'s existing Iroh `Endpoint` and `Router` with paired-peer authorization, zero-duplication serving across all healthy local volumes + `BlobCache`, and an `IrohPeerBackend` (`mode = ReadOnly`, `priority = config.network.peer_priority`) implementing `FileBackend`.

## Scope

### Files / Modules to Create or Modify
- `Cargo.toml` — add `iroh-blobs` if a release compatible with workspace `iroh = "1"` is available (otherwise log the version constraint in `m2/index.md` and implement clean BLAKE3-verified streaming directly over Iroh QUIC on ALPN `b"/dsot/blobs/1"`).
- `crates/core/Cargo.toml` — add `iroh-blobs` (if compatible).
- `crates/core/src/network/blobs.rs` — blob protocol handler registered on `DsotNode`'s `Router`, paired-peer authorization (`paired_devices`, non-deleted), priority-ordered healthy local file lookup via `SharedStore::with_async` (zero duplication of local volume files), and `DsotNode::fetch_blob` + `IrohPeerBackend` implementing `FileBackend`.
- `crates/core/src/network/mod.rs` — pass `StorageConfig` (or local volume map + `BlobCache` root) into `DsotNode::start`, register blob handler on `Router`, expose `DsotNode::fetch_blob` and `IrohPeerBackend`.
- `crates/core/tests/iroh_blobs.rs` — offline two-node Iroh integration test (`RelayMode::Disabled`, direct local addrs).

### Explicit Non-Goals
- Do **not** duplicate files from local volumes into `<data_dir>/blobs/` just to serve them.
- Do **not** allow peers to push/upload or delete blobs on another peer (remote peers are strictly `ReadOnly` / pull-only per ADR 004).
- Do **not** allow unpaired or removed peers to fetch blobs.

## Design Requirements

1. **Paired-Peer Authorization:**
   - Authenticate `connection.remote_id()` against non-deleted `paired_devices` (matching `SyncProtocolHandler`: reject unknown peers with `CLOSE_UNAUTHORIZED` and emit `NodeEvent::PeerRejected`).
2. **Zero-Duplication Healthy Local Resolution:**
   - On incoming request for `blake3`:
     - Look up `local_files_by_blake3(blake3)` via `SharedStore::with_async`.
     - Check matching local volumes (respecting `StorageHealth` + priority order) and `BlobCache`.
     - If the file only exists on a currently `Unavailable` / unmounted volume (or is missing), return `BlobNotAvailable` cleanly.
     - Stream directly from the resolved file path without loading the whole audio file into memory.
3. **`IrohPeerBackend` (`FileBackend` impl):**
   - `kind = BackendKind::Peer`, `mode = StorageMode::ReadOnly`, `priority = config.network.peer_priority`.
   - `upload_from_path` and `delete` always return `Err(DsotError::StorageReadOnly { .. })`.
   - `download_to_cache` fetches over Iroh into `BlobCache::write_verified(expected_blake3, ...)` so end-to-end BLAKE3 integrity is guaranteed.
   - Supports optional explicit peer `SocketAddr` hints for LAN/offline mode (`RelayMode::Disabled`).

## Acceptance Criteria & Edge Cases

- [ ] Two offline `DsotNode` instances (`RelayMode::Disabled`): Node A indexes a test audio file in a local volume, syncs metadata to Node B; Node B fetches the file over Iroh into its `BlobCache` and the downloaded bytes match byte-for-byte.
- [ ] Node A serves directly from its local volume without copying into Node A's `<data_dir>/blobs/`.
- [ ] If Node A's volume is unavailable (moved/unmounted), Node A responds with `BlobNotAvailable` cleanly without crashing.
- [ ] An unpaired or removed peer attempting to fetch a blob is rejected with `UnauthorizedPeer`.
- [ ] Calling `upload_from_path` or `delete` on `IrohPeerBackend` fails with `StorageReadOnly`.

## Verification

```bash
cargo test -p dsot-core --test iroh_blobs
cargo clippy --workspace --all-targets -- -D warnings
```
