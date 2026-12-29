# Task 003: Offline-First Audio Scanner & Tag Matcher (`crates/core/src/files/`)

- **Milestone Index:** [m2/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 002: Milestone 2 — Digital Files](../../plans/002-milestone-2-files.md) (Phase 3)
- **ADRs:** [ADR 004](../../../docs/adr/004-digital-files-and-storage-backends.md)
- **Depends On:** Tasks 001, 002

## Goal

Implement the read-only, offline-first audio library scanner in `crates/core/src/files/`: check each volume's health before scanning (never pruning an unmounted/unavailable volume!), walk healthy volumes, skip unchanged files via `(volume_name, rel_path, mtime_ms, byte_size)`, stream-hash with BLAKE3, extract audio properties & embedded tags via `lofty`, link/create local catalog entities (or queue untagged files in `InboxItem`), and prune genuinely deleted files on healthy volumes.

## Scope

### Files / Modules to Create or Modify
- `Cargo.toml` — add `lofty = "0.22"` (or latest compatible `lofty`) and `walkdir = "2"` to `[workspace.dependencies]`.
- `crates/core/Cargo.toml` — add `lofty` and `walkdir`.
- `crates/core/src/files/mod.rs` — export `StorageHealth`, scanner types, and `scan_volumes`.
- `crates/core/src/files/probe.rs` — `AudioProbe` reading audio properties + embedded tags via `lofty` + streaming BLAKE3 hash (64 KiB buffer, never loading whole audio files into RAM).
- `crates/core/src/files/matcher.rs` — offline catalog linking priority (`Mbid` → `ISRC` → embedded tags → `InboxItem(File)`).
- `crates/core/src/files/scanner.rs` — `ScanOptions` (`force_prune: bool`), `ScanReport` (`volumes_scanned`, `volumes_skipped`, `scanned`, `unchanged`, `added`, `updated`, `pruned`, `inbox_queued`, `errors`), and `scan_volumes(store, own_endpoint_id, volumes, options)`.
- `crates/core/tests/file_scanner.rs` — offline tests using small programmatically generated valid WAV/FLAC/MP3 fixtures.

### Explicit Non-Goals
- Do **not** modify, rename, or move any file inside scanned directories.
- Do **not** call MusicBrainz over the network during `scan`.
- Do **not** implement `BlobCache`, `iroh-blobs`, S3, or CLI commands yet (Tasks 004–008).

## Design Requirements

1. **Unmounted / Unavailable Volume Safety (ADR 004):**
   - Before scanning `(volume_name, config)`:
     - If `!config.path.is_dir()` → record volume in `volumes_skipped` with reason `"path unavailable"` and **do not prune**.
     - If `config.mode == StorageMode::Managed` and `.dsot-volume` exists for previously indexed files (or check marker when present): if a previously indexed `ReadOnly` volume (`local_files_in_volume(name)` non-empty) now has **0 entries** in `config.path` and `!options.force_prune`, treat it as an unmounted mountpoint → skip without pruning and record in `volumes_skipped`!
2. **Relative Path Normalization:**
   - Store `rel_path` in `local_files` as a clean forward-slash path relative to `config.path` (never storing the mount root like `D:\` or `/mnt/nas/`!).
   - Skip hidden dot-files like `.dsot-volume`.
3. **Supported Extensions & Incremental Skip:**
   - Case-insensitive `.flac`, `.mp3`, `.opus`, `.ogg`, `.m4a`, `.aac`, `.wav`.
   - If `local_files` already has `(volume_name, rel_path)` with matching `(mtime_ms, byte_size)`, increment `unchanged` and skip re-hashing/re-probing.
   - Record per-file read/corrupt-tag errors in `ScanReport::errors` without aborting sibling files.
4. **Offline Linking & Peer Advertisement:**
   - Upsert `local_files(source = Volume)` and `AudioAsset` (dedup by `blake3`).
   - Only when `config.advertise_to_peers == true`: register synced `FileLocation(Peer, own_endpoint_id, blake3)`.
   - Resolve `recording_id` in priority order:
     1. Embedded MusicBrainz Recording ID → `find_by_mbid::<Recording>` (or create `Recording` with that `Mbid`).
     2. Embedded ISRC → match existing non-deleted `Recording` with same `isrc`.
     3. Embedded `title` (non-empty) → match or create local `Artist` (case-insensitive name match when `mbid` absent), `ReleaseGroup`, `Release`, `Recording`, and `Track` (if `album` present).
     4. Untagged → leave `recording_id = None` and create a pending `InboxItem(InboxKind::File, ...)` if no non-deleted inbox item for that `asset_id` already exists.
5. **Safe Pruning on Healthy Volumes:**
   - After walking a healthy volume, remove any `local_files` rows in that `volume_name` not seen during the walk.
   - For each pruned `blake3`: if no remaining `local_files` copy lives in any `advertise_to_peers = true` volume (or cache), soft-delete this device's `Peer` `FileLocation` for that asset.

## Acceptance Criteria & Edge Cases

- [ ] Scanning a temp volume with a tagged audio file creates `local_files(volume_name, rel_path)`, `AudioAsset`, `FileLocation(Peer)` (when `advertise_to_peers = true`, and NOT when `false`), and linked catalog entities.
- [ ] Scanning a file with an embedded MusicBrainz Recording ID links directly to an existing `Recording` with that `Mbid`.
- [ ] Scanning an untagged valid WAV file creates `AudioAsset` (`recording_id = None`) + 1 pending `InboxItem(File)` (idempotent on rescan).
- [ ] Re-scanning unchanged files reports `unchanged > 0`, `added == 0`, and leaves `root_hash()` unchanged.
- [ ] Scanning when a volume's path does not exist (or a previously populated `ReadOnly` volume is now an empty directory without `--force-prune`) skips the volume and preserves all `local_files` and `Peer` locations.
- [ ] Deleting a single file from a healthy populated volume and rescanning prunes its `local_files` row and soft-deletes this device's `Peer` location.
- [ ] A corrupted `.flac` file is recorded in `ScanReport::errors` without aborting valid sibling files.

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```
