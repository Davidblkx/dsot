# Task 006: Automatic Album Import Pipeline & Inbox Resolution (`crates/core/src/files/importer/pipeline.rs`)

- **Milestone Index:** [m3/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 003: Milestone 3 — Local File Management](../../plans/003-milestone-3-local-file-management.md) (Phase 4.3)
- **ADRs:** [ADR 004](../../../docs/adr/004-digital-files-and-storage-backends.md), [ADR 005](../../../docs/adr/005-local-file-import-organization-and-tagging.md)
- **Depends On:** Tasks 001, 003, 005

## Goal

Implement `import_directory` in `crates/core/src/files/importer/pipeline.rs` tying together album grouping, provider-agnostic matching, structured copy/move into a `managed` volume, optional `--write-tags` (respecting `no_metadata`), `--dry-run`, `--as-is`, explicit `--mbid` manual resolution, and automatic `InboxItem` creation & auto-resolution.

## Scope

### Files / Modules to Create or Modify
- `crates/core/src/files/importer/pipeline.rs` — `ImportMode` (`Copy`, `Move`), `ImportOptions`, `ImportedAlbum`, `InboxRoutedAlbum`, `ImportReport`, and `import_directory(storage, source_dir, provider: Option<&dyn CatalogProvider>, options)`.
- `crates/core/src/files/importer/mod.rs` — export `ImportMode`, `ImportOptions`, `ImportReport`, `import_directory`.
- `crates/core/tests/file_importer_pipeline.rs` — thorough offline integration tests using mock `CatalogProvider` and generated audio fixtures.

### Explicit Non-Goals
- Do **not** implement CLI argument parsing yet (Task 007).
- Do **not** import `music_brainz` types into `pipeline.rs`.

## Design Requirements

1. **Target Volume Validation:**
   - Default `target_volume = "default"`.
   - Enforce `StorageMode::Managed` (else `StorageReadOnly`) and `StorageHealth::Available` (else `StorageUnavailable`).
   - If `options.write_tags` is `true` and `target_volume.no_metadata` is `true` → fail early with `StorageNoMetadata(target_volume)` (before copying anything!).
2. **Per-Group Execution:**
   - **Explicit `--mbid <id>` mode:** Look up that single release via `provider.lookup_release(id)` and align tracks; error cleanly if multiple unrelated album groups exist or track count cannot be mapped.
   - **`--as-is` mode (or `provider.is_none()`):** Skip provider lookup; create/link local entities from embedded tags (including `recording.artist_id` for albumless files!).
   - **Auto-match mode:** Run `match_album_group(group, provider, options.min_confidence)`:
     - On `Matched { release, score, track_map }`:
       - If `options.dry_run`: record planned destination paths in `ImportReport` without touching disk or SQLite.
       - Otherwise: persist `CatalogRelease` via `save_catalog_release`, copy each audio file into `target_volume` using its rendered `layout` (if `options.write_tags`, write canonical tags to the destination temp file via `write_tags_to_file` *before* final BLAKE3 indexing and atomic rename!), upsert `AudioAsset` + `local_files(Volume)` + `Peer` `FileLocation` (if `advertise_to_peers`).
       - If `options.mode == ImportMode::Move`: remove source file **only after** the destination copy is verified and committed to SQLite (never delete a source file if copy/tag/DB failed!).
       - Auto-resolve any pending `InboxItem` whose content references this group's `source_dir` (`item.resolve(release.id)`).
     - On `Unmatched` / `Ambiguous` / `ProviderError`:
       - Leave source files untouched.
       - Unless `options.dry_run`, create a pending `InboxItem(InboxKind::Release, ...)` (idempotent per normalized `source_dir` path) containing the folder path, track count, failure reason, and top suggested candidate IDs so the user can manually run `dsot file import <dir> --mbid <ID>` or `--as-is`.
3. **Deduplication:**
   - If a file's exact `blake3` already exists in `target_volume`, skip copying/duplicating it (and still link/update its `AudioAsset` if needed).

## Acceptance Criteria & Edge Cases

- [ ] High-confidence match from mock `CatalogProvider` imports Artist/ReleaseGroup/Release/Recordings/Tracks, copies files into `target_volume` using `{artist}/{year} - {album}/{disc_prefix}{track:02} - {title}.{ext}`, and records `AudioAsset` + `local_files` + `FileLocation(Peer)`.
- [ ] `write_tags = true` writes canonical tags + MBIDs into the imported copy and indexes the post-tag BLAKE3 hash; fails with `StorageNoMetadata` if `target_volume.no_metadata == true`.
- [ ] `mode = Move` removes source files only after verified copy; `dry_run = true` leaves source, target, and SQLite completely untouched.
- [ ] Unmatched / ambiguous / rate-limited group leaves source files untouched and creates 1 pending `InboxItem` (idempotent on re-run).
- [ ] Re-running `import_directory` on that folder with `explicit_release_id = Some(id)` imports the album and marks the pending `InboxItem` as `Resolved`.
- [ ] `--as-is` imports an albumless single and links `recording.artist_id = Some(artist.id)`.

## Verification

```bash
cargo test -p dsot-core --test file_importer_pipeline
cargo clippy --workspace --all-targets -- -D warnings
```
