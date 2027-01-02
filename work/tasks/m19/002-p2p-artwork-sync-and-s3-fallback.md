# Task 002: P2P Artwork Sync via `iroh-blobs` & Optional S3 Mirror/Fallback (`crates/core`)

- **Index:** [work/tasks/m19/index.md](./index.md)
- **Parent Plan:** [Plan 019](../../plans/019-milestone-19-artwork-backend.md)
- **Depends On:** [001-artwork-schema-model-and-cover-store.md](./001-artwork-schema-model-and-cover-store.md)

## Scope

### In Scope
1. **Serve covers through existing `iroh-blobs` (`crates/core/src/network/blob_store.rs`, `network/blobs.rs`, `network/mod.rs`):**
   - Pass `CoverStore` (or `data_dir`) into `BlobProtocolHandler` / `blob_store::spawn`.
   - When `export` handles an `ExportBao` request for `hash`:
     1. Look up audio copies via `LocalStorage::copies(&hash)` as today.
     2. If none found, check `CoverStore::path(&hash)`—if the file exists, serve it via the same validated `PreOrderOutboard` streaming path.
   - No new ALPNs or protocols; existing `PeerGuard` authentication continues to gate all blob transfers.
   - Add a lightweight helper on `IrohPeerBackend` (e.g. `download_raw_blob(blake3, expected_size) -> Result<Vec<u8>>` or streaming directly into `CoverStore::put_verified`) so covers do not require an `AudioAsset` row or write into `BlobCache`.
2. **Eager P2P cover sync & S3 fallback (`crates/core/src/artwork/sync.rs` *(new)*):**
   - `ArtworkSyncReport { checked, already_local, fetched_from_peers, fetched_from_s3, missing, errors }`.
   - `sync_missing_artwork(...)`:
     - Query active `artworks` rows whose `blake3` is not yet in `CoverStore`.
     - For each unique missing `(blake3, byte_size)` (with bounded concurrency, e.g. 4 in flight):
       1. Try online paired peers via `iroh-blobs`, writing atomically via `CoverStore::put_verified`.
       2. If no peer provides it and S3 backends are configured, try fetching `<prefix>covers/<aa>/<blake3>` in ascending backend priority order.
   - Wire automatic non-blocking cover sync into:
     - `AutoSync` (`crates/core/src/app/auto_sync.rs`) after sync completes when new/missing covers exist.
     - Explicit `App::sync_network()` (`crates/core/src/app/devices.rs`) so `dsot sync` pulls missing covers automatically.
3. **Optional S3 cover mirroring (`crates/core/src/files/s3.rs`, `crates/core/src/artwork/sync.rs`):**
   - Add generic raw-object `get_object_bytes(key)` / `put_object_bytes(key, bytes, content_type)` helpers on `S3Backend` (or thin wrapper) using key `<prefix>covers/<aa>/<blake3>` and `Content-Type: image/jpeg`.
   - When `auto_mirror` is enabled on a `managed` S3 backend, mirror newly stored covers to S3 (best-effort, non-blocking on failure) and include missing covers in mirror sweeps if appropriate.

### Non-Goals
- Local sidecar/embedded extraction or online catalog providers (Task 003).
- CLI, HTTP, or FFI endpoints (Task 004).
- Serving covers via a separate Iroh ALPN.

## Acceptance Criteria & Edge Cases
- **2-node Iroh integration test:** Device A ingests a release cover and an artist photo into its `CoverStore` + `artworks` table; Device B pairs and syncs with Device A; Device B automatically pulls both cover blobs over `iroh-blobs` into its own `<data_dir>/covers/<aa>/<blake3>` with verified BLAKE3 hashes and zero external HTTP requests!
- Unauthorized/unpaired peer requesting a cover hash via `iroh-blobs` is rejected by `PeerGuard`.
- If a peer is offline or lacks a cover file, `sync_missing_artwork` records it in `missing` cleanly without failing the whole sync pass.
- Mock-HTTP S3 test verifies uploading `<prefix>covers/<aa>/<blake3>` and downloading/verifying it on a second device when no peer is online.
- Corrupted bytes from a peer or S3 fail BLAKE3 verification and are never committed to `CoverStore`.

## Verification Commands
```bash
cargo fmt --all --check
cargo clippy -p dsot-core --all-targets -- -D warnings
cargo test -p dsot-core
```
