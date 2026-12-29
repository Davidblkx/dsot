# Task 002: 3-Layer File Domain Model & Additive Migration (`003_files.sql`)

- **Milestone Index:** [m2/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 002: Milestone 2 — Digital Files](../../plans/002-milestone-2-files.md) (Phase 2)
- **ADRs:** [ADR 001](../../../docs/adr/001-sync-and-schema-evolution.md), [ADR 004](../../../docs/adr/004-digital-files-and-storage-backends.md)
- **Depends On:** None (can run in parallel with Task 001)

## Goal

Add the pure-Rust 3-layer digital file domain types (`AudioAsset`, `AudioCodec`, `FileLocation`, `BackendKind`, `LocalFile`, `LocalFileSource`, `FilePin`), the additive SQLite migration `003_files.sql` (`schema_epoch = 1`), explicit table projectors for `audio_assets` and `file_locations`, `LibraryService` file/local/pin APIs, and a mixed-version M1 ↔ M2 sync test.

## Scope

### Files / Modules to Create or Modify
- `crates/core/src/model/audio_asset.rs` — `AudioCodec` (lossless enum via `lossless_enum!`), `AudioAsset`.
- `crates/core/src/model/file_location.rs` — `BackendKind` (lossless enum), `FileLocation`.
- `crates/core/src/model/local_file.rs` — device-local `LocalFile`, `LocalFileSource` (`Volume`, `Cache`), `FilePin`.
- `crates/core/src/model/mod.rs` — re-export new file model types.
- `crates/core/src/storage/sql/003_files.sql` — additive migration creating synced projection tables (`audio_assets`, `file_locations`) and device-local tables (`local_files`, `file_pins`).
- `crates/core/src/storage/migrations.rs` — append `include_str!("sql/003_files.sql")` to `MIGRATIONS` (keep `SCHEMA_EPOCH = 1`!).
- `crates/core/src/storage/entities/files.rs` — `LibraryEntity` impls for `AudioAsset` and `FileLocation`, registered in `entities::projectors()`.
- `crates/core/src/storage/entities/mod.rs` — wire `files` module into `projectors()`.
- `crates/core/src/storage/files.rs` — `LibraryService` methods for assets, locations, `local_files`, and `file_pins`.
- `crates/core/src/storage/mod.rs` — declare `mod files;`.
- `crates/core/tests/sync_integration.rs` — add a mixed-version M1 ↔ M2 test proving an M1-only projector store relays `audio_assets` and `file_locations` intact and converges to the exact same `root_hash`.

### Explicit Non-Goals
- Do **not** implement audio scanning (`lofty`), `BlobCache`, `iroh-blobs`, or S3 yet (Tasks 003–006).
- Do **not** bump `SCHEMA_EPOCH` (must remain `1`!).
- Do **not** store `local_files` or `file_pins` in `sync_cells`.

## Design Requirements

1. **Synced Entities (`sync_cells` + projection tables):**
   - `AudioCodec`: `Flac`, `Mp3`, `Opus`, `Aac`, `OggVorbis`, `Wav`, `Alac`, `Custom(String)` (lossless `as_str` / `From<String>`, plus `file_extension(&self) -> &str` helper e.g. `"flac"`, `"mp3"`, `"opus"`, `"m4a"`, `"ogg"`, `"wav"`).
   - `AudioAsset` (`audio_assets`):
     - `id: EntityId`, `blake3: String` (64 lowercase hex chars), `recording_id: Option<EntityId>`, `codec: AudioCodec`, `bitrate_kbps: Option<u32>`, `sample_rate_hz: Option<u32>`, `channels: Option<u16>`, `duration_ms: Option<u64>`, `byte_size: u64`, `deleted: bool`.
     - Indexes on `(blake3)` and `(recording_id)`.
   - `BackendKind`: `Peer`, `S3`, `GoogleDrive`, `Custom(String)` (lossless).
   - `FileLocation` (`file_locations`):
     - `id: EntityId`, `asset_id: EntityId`, `backend_kind: BackendKind`, `backend_ref: String`, `locator: String`, `deleted: bool`.
     - Indexes on `(asset_id)` and `(backend_kind, backend_ref)`.
2. **Device-Local Tables (NOT synced):**
   - `local_files`:
     ```sql
     CREATE TABLE local_files (
         volume_name      TEXT NOT NULL, -- named volume or '_cache'
         rel_path         TEXT NOT NULL, -- forward-slash relative path within volume
         blake3           TEXT NOT NULL,
         source           TEXT NOT NULL, -- 'volume' | 'cache'
         mtime_ms         INTEGER NOT NULL,
         byte_size        INTEGER NOT NULL,
         last_accessed_ms INTEGER NOT NULL,
         PRIMARY KEY (volume_name, rel_path)
     ) STRICT;
     CREATE INDEX idx_local_files_blake3 ON local_files (blake3);
     CREATE INDEX idx_local_files_source_lru ON local_files (source, last_accessed_ms);
     ```
   - `file_pins`:
     ```sql
     CREATE TABLE file_pins (
         asset_id     BLOB PRIMARY KEY,
         pinned_at_ms INTEGER NOT NULL
     ) STRICT;
     ```
3. **`LibraryService` File Helpers:**
   - Synced queries: `find_asset_by_blake3(blake3)`, `assets_of(recording_id)`, `locations_of(asset_id)`, `register_location(asset_id, kind, backend_ref, locator)` (idempotent upsert), `remove_location(asset_id, kind, backend_ref)` (soft-deletes matching locations).
   - Local queries (never touch `sync_cells` or `sync_merkle`!): `upsert_local_file(&LocalFile)`, `local_file(volume_name, rel_path)`, `local_files_by_blake3(blake3)`, `local_files_in_volume(volume_name)`, `local_files_by_source(source)`, `remove_local_file(volume_name, rel_path)`, `touch_local_file(volume_name, rel_path, now_ms)`, `pin_asset(asset_id)`, `unpin_asset(asset_id)`, `is_pinned(asset_id)`, `list_pins()`.

## Acceptance Criteria & Edge Cases

- [ ] CRUD + soft-delete works for `AudioAsset` and `FileLocation` via `LibraryService`.
- [ ] `upsert_local_file`, `remove_local_file`, `pin_asset`, and `unpin_asset` never change `DsotStore::root_hash()`.
- [ ] `register_location` is idempotent (calling twice with the same `(asset_id, kind, backend_ref, locator)` does not create duplicate rows).
- [ ] Mixed-version sync test proves `audio_assets` and `file_locations` sync cleanly between two stores and relay cleanly through a store with only M1 projectors.

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```
