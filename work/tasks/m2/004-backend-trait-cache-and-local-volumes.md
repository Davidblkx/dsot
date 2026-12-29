# Task 004: `FileBackend` Trait, `BlobCache`, `LocalVolumeBackend` (with `remap`), and Priority `FileFetcher`

- **Milestone Index:** [m2/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 002: Milestone 2 — Digital Files](../../plans/002-milestone-2-files.md) (Phase 4)
- **ADRs:** [ADR 002](../../../docs/adr/002-configuration.md), [ADR 004](../../../docs/adr/004-digital-files-and-storage-backends.md)
- **Depends On:** Tasks 001, 002

## Goal

Implement the unified `StorageHealth` & async `FileBackend` trait, the content-addressed `BlobCache` (`<data_dir>/blobs/` with atomic BLAKE3 verification, pins, and LRU eviction), `LocalVolumeBackend` (`.dsot-volume` `volume_id` marker, `layout` path rendering, and comment-preserving `remap_local_volume` via `toml_edit`), and the priority-ordered `FileFetcher`.

## Scope

### Files / Modules to Create or Modify
- `Cargo.toml` — add `toml_edit = "0.22"` (or latest compatible `toml_edit`) to `[workspace.dependencies]`.
- `crates/core/Cargo.toml` — add `toml_edit`.
- `crates/core/src/error.rs` — add file/storage error variants (`HashMismatch`, `BlobNotAvailable`, `StorageReadOnly`, `StorageUnavailable`, `VolumeMarkerMismatch`, `BackendNotConfigured`, `Backend`).
- `crates/core/src/files/backend.rs` — `StorageHealth`, `BoxFuture`, async `FileBackend` trait (`kind`, `name`, `priority`, `mode`, `health`, `exists`, `download_to_cache`, `upload_from_path`, `delete`), and `FileFetcher`.
- `crates/core/src/files/cache.rs` — `BlobCache`, `CacheStatus`, `PruneReport`, atomic `write_verified` (temp file + streaming BLAKE3 + rename), `resolve_cached_path`, and LRU `prune`.
- `crates/core/src/files/volume.rs` — `LocalVolumeBackend` (`.dsot-volume` `volume_id` marker on `managed` volumes, `health()`, `render_layout` with safe filename sanitization, `resolve_local_path` across all healthy local volumes + cache in priority order) and `remap_local_volume(config_path, volume_name, new_path)` using `toml_edit`.
- `crates/core/src/files/mod.rs` — export all new types and functions.

### Explicit Non-Goals
- Do **not** implement `iroh-blobs` or S3 concrete backends yet (Tasks 005 and 006).
- Do **not** implement bulk `sync_to_storage` orchestration yet (Task 007).

## Design Requirements

1. **`BlobCache` (`<data_dir>/blobs/<aa>/<blake3>`):**
   - Validate `blake3` is 64 lowercase hex chars before building any path (prevents path traversal).
   - `write_verified(expected_blake3, reader)` streams to `<data_dir>/blobs/.tmp/<uuid>`, hashes incrementally with `blake3`, deletes temp file and returns `HashMismatch` on mismatch, else `sync_all()` + atomic rename + `local_files(volume_name = "_cache", source = Cache)`.
   - `prune(store, own_endpoint_id, advertised_volumes, max_bytes)` evicts LRU `source == Cache` entries ordered by `last_accessed_ms ASC`, skipping any entry whose `blake3` belongs to a pinned `AudioAsset` (never touching `source == Volume` files!).
2. **`LocalVolumeBackend` & `.dsot-volume` Marker:**
   - `managed` volumes create/read `<root>/.dsot-volume` containing a small TOML/text `volume_id = "<uuid>"` on first write/init.
   - `render_layout(template, artist, album, disc, track, title, ext)` renders e.g. `"{artist}/{album}/{disc}-{track:02} - {title}.{ext}"` with fallbacks (`"Unknown Artist"`, `"Unknown Album"`, `"Untitled"`) and sanitizes path separators/control characters (`/` `\` `:` `*` `?` `"` `<` `>` `|`) so metadata can never escape the volume root!
   - `upload_from_path` / `delete` refuse with `StorageReadOnly` when `mode == StorageMode::ReadOnly`.
3. **Comment-Preserving `remap_local_volume(config_path, volume_name, new_path)`:**
   - Verifies `new_path.is_dir()`.
   - If the old path (or `new_path`) has a `.dsot-volume` marker and both exist with *different* `volume_id`s, fail with `VolumeMarkerMismatch` (prevents binding the wrong USB drive!).
   - Parses `config_path` with `toml_edit::DocumentMut`, updates only `storage.local.<volume_name>.path = new_path`, and writes back atomically—preserving all user comments and formatting.
4. **Unified Priority `FileFetcher`:**
   - Sorts all candidate sources (local volumes by `LocalVolumeConfig::priority`, cache by `cache_priority`, remote `FileBackend`s matching synced `FileLocation`s by `backend.priority()`) in ascending `priority` order.
   - Skips any backend whose `health()` is `Unavailable`.
   - On local hit: verifies file exists, updates `last_accessed_ms`, returns path immediately without touching remote backends.
   - On remote hit: downloads via `BlobCache::write_verified`, records `local_files(Cache)` and `FileLocation(Peer, own_endpoint_id, blake3)`, and returns the cached path.

## Acceptance Criteria & Edge Cases

- [ ] `write_verified` rejects mismatched bytes with `HashMismatch` (leaving no temp/target file) and rejects path-traversal hashes like `"../evil"`.
- [ ] `prune` evicts oldest unpinned cache entries first, never evicts pinned assets, and never touches `source == Volume` files.
- [ ] `render_layout` sanitizes dangerous characters (`AC/DC`, `..`, `:`) so rendered paths always stay inside the volume root.
- [ ] `remap_local_volume` updates `storage.local.<name>.path` while preserving surrounding `# comments` in `config.toml`, and rejects mismatched `.dsot-volume` `volume_id`s.
- [ ] `FileFetcher` tested with mock `FileBackend`s proves: lower priority number wins, `Unavailable` high-priority backend falls through to next backend, and corrupted streams fail with `HashMismatch`.

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```
