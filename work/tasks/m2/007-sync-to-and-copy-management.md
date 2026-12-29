# Task 007: Unified `sync-to`, `upload`, and `remove-copy` (`crates/core/src/files/sync_to.rs`)

- **Milestone Index:** [m2/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 002: Milestone 2 — Digital Files](../../plans/002-milestone-2-files.md) (Phase 4 & 7 core logic)
- **ADRs:** [ADR 004](../../../docs/adr/004-digital-files-and-storage-backends.md)
- **Depends On:** Tasks 004, 005, 006

## Goal

Implement the unified copy-management and mirror service in `crates/core/src/files/sync_to.rs` so `upload_asset`, `remove_copy`, and `sync_to_storage` work identically across **any `managed` storage**—whether it's the `"default"` local music folder, an external HDD, an MP3 player/DAP, or an S3-compatible bucket—while enforcing `read_only` safety and `Peer` pull-only rules.

## Scope

### Files / Modules to Create or Modify
- `crates/core/src/files/sync_to.rs` — `AssetSelector` (`All`, `Pinned`, `Artist(EntityId)`, `Release(EntityId)`), `SyncToOptions` (`selector`, `delete_orphans: bool`), `SyncToReport` (`already_present`, `copied`, `deleted`, `skipped_unavailable`, `errors`), `upload_asset`, `remove_copy`, and `sync_to_storage`.
- `crates/core/src/files/mod.rs` — export `AssetSelector`, `SyncToOptions`, `SyncToReport`, `upload_asset`, `remove_copy`, `sync_to_storage`.
- `crates/core/tests/file_sync_to.rs` — offline tests exercising `upload_asset`, `remove_copy`, and `sync_to_storage` against both a `managed` local volume (verifying rendered `layout` paths and `.dsot-volume` marker) and a mock `managed` S3 backend, plus `read_only` / `Unavailable` error handling.

### Explicit Non-Goals
- Do **not** implement CLI subcommands yet (Tasks 008–009).
- Do **not** transcode audio files during `sync_to_storage` (Milestone 3).

## Design Requirements

1. **Mode & Health Enforcement:**
   - Before writing or deleting, verify `target.mode() == StorageMode::Managed` (else `Err(DsotError::StorageReadOnly)`).
   - Verify `target.health()` is `StorageHealth::Available` (else `Err(DsotError::StorageUnavailable)`).
2. **`upload_asset(store, cache, fetcher, target, asset_id)`:**
   - Resolves the asset locally (or fetches via priority-ordered `FileFetcher` from peers/S3 if not yet local!).
   - For a `managed` local volume: renders target `rel_path` using the volume's `layout` template and the asset's linked `Recording`/`Track`/`Release`/`Artist` metadata (falling back cleanly if unlinked), copies with BLAKE3 verification, updates `local_files(source = Volume)`, and if `advertise_to_peers == true` registers `FileLocation(Peer)`.
   - For a `managed` S3 backend: uploads to `<prefix><blake3[0..2]>/<blake3>` and registers synced `FileLocation(S3, target.name(), key)`.
3. **`remove_copy(store, target, asset_id)`:**
   - Deletes the copy on `target` (`delete` on S3 or removing file in `managed` local volume), removes `local_files` (for local volume) or soft-deletes the matching `FileLocation(S3)` (and `FileLocation(Peer)` if no remaining advertised local copy exists). Never deletes `AudioAsset` itself!
4. **`sync_to_storage(store, cache, fetcher, target, options)`:**
   - Resolves the selected set of non-deleted `AudioAsset`s matching `AssetSelector`.
   - For each selected asset: if already present on `target` (`exists`), increment `already_present`; else upload via `upload_asset` and increment `copied` (recording per-asset missing-source failures in `skipped_unavailable` rather than aborting the whole mirror!).
   - If `options.delete_orphans` is `true`: delete any copies on `target` whose `AudioAsset` is deleted or outside the selected set, updating `local_files` / `file_locations` accordingly.

## Acceptance Criteria & Edge Cases

- [ ] `sync_to_storage` to a `managed` local volume (simulating an MP3 player) creates organized `Artist/Album/1-01 - Title.wav` files, skips already-synced files on re-run, and removes unselected files when `delete_orphans = true`.
- [ ] `sync_to_storage` to a mock `managed` S3 backend uploads missing objects, records synced `FileLocation(S3)` rows, and deletes orphaned objects when `delete_orphans = true`.
- [ ] `upload_asset`, `remove_copy`, and `sync_to_storage` all fail with `StorageReadOnly` on `read_only` local volumes, `read_only` S3 backends, and `IrohPeerBackend`.
- [ ] `sync_to_storage` fails cleanly with `StorageUnavailable` when the target volume/backend is unmounted/unavailable.

## Verification

```bash
cargo test -p dsot-core --test file_sync_to
cargo clippy --workspace --all-targets -- -D warnings
```
