# Task 003: Opt-In Tag Writing (`lofty`) & `no_metadata` Hash Protection

- **Milestone Index:** [m3/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 003: Milestone 3 — Local File Management](../../plans/003-milestone-3-local-file-management.md) (Phase 3)
- **ADRs:** [ADR 002](../../../docs/adr/002-configuration.md), [ADR 005](../../../docs/adr/005-local-file-import-organization-and-tagging.md)
- **Depends On:** None (can run in parallel with Tasks 001 & 004)

## Goal

Add the `no_metadata: bool` configuration option on local volumes (default `false` for `managed`, always `true` for `read_only`) and S3 backends (default `true`), and implement opt-in atomic tag writing via `lofty` (`write_asset_tags` / `write_tags_to_path`) with safe BLAKE3 re-hashing and `AudioAsset` / `local_files` / `Peer` location updates.

## Scope

### Files / Modules to Create or Modify
- `crates/core/src/config/storage.rs` & `crates/core/src/config/storage/parse.rs` & `template.rs` — add `pub no_metadata: bool` to `LocalVolumeConfig` (default `false`, forced/treated `true` on `ReadOnly`) and `S3BackendConfig` (default `true`).
- `crates/core/src/error.rs` — add `StorageNoMetadata(String)` error variant.
- `crates/core/src/files/tags.rs` — `CanonicalTags`, `TagWriteOptions` (`target_volume: Option<String>`, `force: bool`), `TagWriteStatus` (`Updated`, `Unchanged`, `SkippedNoMetadata`, `SkippedNotLocal`), `TagWriteReport`, `write_tags_to_file(path, &CanonicalTags)` (atomic temp-file write via `lofty` returning new `(blake3, byte_size)`), and `write_asset_tags(storage, asset_id, options)`.
- `crates/core/src/files/mod.rs` — export tag-writing types and functions.
- `crates/core/tests/file_tags.rs` — offline tests using generated FLAC/MP3/WAV fixtures.

### Explicit Non-Goals
- Do **not** embed cover art yet.
- Do **not** automatically write tags when catalog entities are edited in `LibraryService`.
- Do **not** implement album import or CLI commands yet (Tasks 006–007).

## Design Requirements

1. **`no_metadata` Protection (ADR 005):**
   - `LocalVolumeConfig::no_metadata`: default `false`. If `mode == ReadOnly`, refuse with `StorageReadOnly`. If `no_metadata == true`, refuse with `StorageNoMetadata(volume_name)`.
   - `S3BackendConfig::no_metadata`: default **`true`**. Before mutating an `AudioAsset` in `write_asset_tags`, inspect its non-deleted `FileLocation`s: if `!options.force` and any location points to a configured S3/cloud backend with `no_metadata == true` (or any unconfigured cloud `S3`/`GoogleDrive` location, which defaults safe-true!), return `TagWriteStatus::SkippedNoMetadata` without touching the file!
2. **Canonical Tags Written via `lofty`:**
   - Build `CanonicalTags` from DSOT's SQLite catalog (`Recording`, linked `Track`, `Release`, `ReleaseGroup`, `Artist`):
     - `title`, `artist`, `album_artist`, `album`, `track_number`, `track_total`, `disc_number`, `disc_total`, `release_date` / `year`, `isrc`, `barcode`, `label`.
     - MusicBrainz IDs when present: `recording_mbid`, `release_mbid`, `release_group_mbid`, `artist_mbid`, `track_mbid`.
   - Use `lofty` to write into the appropriate primary tag type for the file format (e.g. VorbisComments for FLAC/Ogg/Opus, ID3v2 for MP3/WAV, MP4 ilst for M4A).
3. **Atomic Write & BLAKE3 Update:**
   - Copy source file to sibling temp file `<dir>/.<name>.dsot-tag.<uuid>.tmp`.
   - Write tags via `lofty` to the temp file, `sync_all()`, stream-hash `new_blake3` and `new_byte_size`.
   - If `new_blake3 == old_blake3`, remove temp file and return `TagWriteStatus::Unchanged`.
   - Otherwise atomically rename temp file over original path (clean up temp file on any error!).
   - In SQLite: update `local_files(volume_name, rel_path)` (`blake3`, `mtime_ms`, `byte_size`), update `AudioAsset` (`blake3`, `byte_size`), and refresh this device's `Peer` `FileLocation` for both `old_blake3` and `new_blake3` via `LocalStorage::update_advertisement`.

## Acceptance Criteria & Edge Cases

- [ ] Writing tags to a generated MP3/FLAC/WAV fixture on a `managed` volume round-trips all written tags and MBIDs when re-read by `AudioProbe::read`.
- [ ] `AudioAsset.blake3`, `AudioAsset.byte_size`, `local_files`, and this device's `Peer` `FileLocation` all reflect the new hash after writing.
- [ ] Calling `write_asset_tags` on a `read_only` volume fails with `StorageReadOnly`; calling on a `managed` volume with `no_metadata = true` fails with `StorageNoMetadata`.
- [ ] An `AudioAsset` with a synced `FileLocation(S3, "b2", ...)` where `b2.no_metadata == true` returns `SkippedNoMetadata` by default, and writes cleanly when `force = true`.
- [ ] Re-running `write_asset_tags` when tags already match returns `Unchanged` (or identical bytes) and leaves the file intact on any write error.

## Verification

```bash
cargo test -p dsot-core --test file_tags
cargo clippy --workspace --all-targets -- -D warnings
```
