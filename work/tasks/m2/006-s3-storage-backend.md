# Task 006: S3-Compatible Cloud Storage Backend (`crates/core/src/files/s3.rs`)

- **Milestone Index:** [m2/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 002: Milestone 2 — Digital Files](../../plans/002-milestone-2-files.md) (Phase 6)
- **ADRs:** [ADR 002](../../../docs/adr/002-configuration.md), [ADR 004](../../../docs/adr/004-digital-files-and-storage-backends.md)
- **Depends On:** Tasks 001, 004

## Goal

Implement an S3-compatible `FileBackend` (`S3Backend`) in `crates/core/src/files/s3.rs` supporting AWS S3, Backblaze B2, Cloudflare R2, and MinIO with unified `health()`, `priority`, and `mode` (`ReadOnly` | `Managed`), verified 100% offline against a local mock HTTP server.

## Scope

### Files / Modules to Create or Modify
- `Cargo.toml` — add lightweight SigV4 signing crates (e.g. `hmac`, `sha2` over workspace `reqwest`, OR `object_store` with `aws` feature—prefer lean compile times and zero heavy AWS SDK bloat; document choice if deviating!).
- `crates/core/Cargo.toml` — add chosen S3/signing dependency (and `reqwest` if using direct SigV4 over `reqwest`).
- `crates/core/src/files/s3.rs` (plus `s3_sigv4.rs` if implementing direct SigV4 signing, keeping files under 300 prod lines!) — `S3Backend` implementing `FileBackend` (`kind = BackendKind::S3`, `name`, `priority`, `mode`, `health`, `exists`, `download_to_cache`, `upload_from_path`, `delete`), plus `build_s3_backends(&StorageConfig)`.
- `crates/core/src/files/mod.rs` — export `S3Backend` and `build_s3_backends`.
- `crates/core/tests/s3_backend.rs` — 100% offline integration tests using a local `tokio::net::TcpListener` mock S3 HTTP server.

### Explicit Non-Goals
- Do **not** implement Google Drive OAuth2 in this task.
- Do **not** require live AWS/B2/R2 credentials or internet access in `cargo test`.
- Do **not** sync S3 credentials or endpoints into `sync_cells`.

## Design Requirements

1. **Object Key Convention:**
   - Normalized `prefix` (strip leading `/`, ensure trailing `/` if non-empty) + `<blake3[0..2]>/<blake3>`.
2. **Endpoint & Path Style:**
   - Supports AWS default (`https://<bucket>.s3.<region>.amazonaws.com/<key>` or path-style `https://s3.<region>.amazonaws.com/<bucket>/<key>`) AND custom `endpoint` URLs (`http://127.0.0.1:<port>`, B2, R2, MinIO) respecting `config.path_style`.
3. **Health, Mode & Credentials:**
   - `health()` returns `StorageHealth::Unavailable` if `access_key_id` or `secret_access_key` is missing (with a clear hint naming the backend and `DSOT_S3_<NAME>_*` env vars), or if a connectivity probe fails.
   - `upload_from_path` and `delete` fail immediately with `DsotError::StorageReadOnly` when `config.mode == StorageMode::ReadOnly`.
   - `download_to_cache` streams response bytes through `BlobCache::write_verified(expected_blake3, ...)` so corrupted S3 responses fail with `HashMismatch` without polluting the cache.
   - Never log or include `secret_access_key` in error messages.

## Acceptance Criteria & Edge Cases

- [ ] Offline mock-server tests verify `PUT` (`upload_from_path`), `HEAD` (`exists` 200 vs 404), `GET` (`download_to_cache`), `DELETE` (`delete`), and SigV4 `Authorization` header presence.
- [ ] Both `path_style = true` and `path_style = false` URL construction are unit-tested.
- [ ] `mode = ReadOnly` rejects `upload_from_path` and `delete` with `StorageReadOnly` while allowing `exists` and `download_to_cache`.
- [ ] Corrupted bytes returned by the mock S3 server fail with `HashMismatch` and leave no partial file in `BlobCache`.
- [ ] Missing credentials return `StorageHealth::Unavailable` cleanly without leaking secrets.
- [ ] Integrates cleanly with `FileFetcher` (e.g., falling back from an `Unavailable` peer to `S3Backend`).

## Verification

```bash
cargo test -p dsot-core --test s3_backend
cargo clippy --workspace --all-targets -- -D warnings
```
