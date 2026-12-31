# Task 001: ACL-Safe File Writes & Core Artist Aggregator (Release Counts, Duplicates, CRDT Merge)

- **Index:** [work/tasks/m14/index.md](./index.md)
- **Parent Plan:** [Plan 014](../../plans/014-milestone-14-artist-aggregator-library-polish.md)
- **Depends On:** None

## Scope

### In Scope
1. **ACL-safe `set_permissions` ([fix_write.md](../../thoughts/fix_write.md)):**
   - `crates/core/src/config/edit.rs` (`replace_file`) and `crates/core/src/files/tags.rs` (`write_verified`).
   - Introduce a small shared or local helper `allow_permission_refusal(path: &Path, result: io::Result<()>) -> io::Result<()>` that logs at `debug` and returns `Ok(())` when `error.kind()` is `ErrorKind::PermissionDenied | ErrorKind::Unsupported`, while returning all other errors unchanged.
   - Delete `work/thoughts/fix_write.md` once fixed and tested.
2. **Artist summaries with release count:**
   - `crates/core/src/storage/artists.rs` *(new)* + `crates/core/src/storage/mod.rs` + `crates/core/src/app/library.rs` / `library_types.rs`.
   - Define `ArtistSummary { #[serde(flatten)] pub artist: Artist, pub release_count: usize }`.
   - Implement `LibraryService::list_artist_summaries() -> Result<Vec<ArtistSummary>>` using a single SQL query (`LEFT JOIN release_groups ... LEFT JOIN releases ... WHERE a.deleted = 0 GROUP BY a.id`) — zero N+1 queries.
   - Expose `App::list_artist_summaries(&self) -> Result<Vec<ArtistSummary>>`.
3. **Suggested duplicate artist groups:**
   - Define `DuplicateArtistGroup { pub key: String, pub artists: Vec<ArtistSummary> }`.
   - Implement `LibraryService::duplicate_artist_groups() -> Result<Vec<DuplicateArtistGroup>>` and `App::duplicate_artist_groups()`.
   - Normalization: Unicode lowercase + strip diacritics (reuse `catalog::text`), replace standalone `&` with `and`, strip leading `"the "` (when followed by another word), strip all non-alphanumeric characters (`AC/DC` → `acdc`, `The Beatles` → `beatles`, `Simon & Garfunkel` → `simonandgarfunkel`).
   - Also group artists sharing the same non-null `mbid`, or where an artist's non-deleted `ArtistAlias` normalizes to another artist's normalized name. Only return groups with `artists.len() >= 2`, sorted deterministically.
4. **CRDT-safe artist merge:**
   - Define `MergeArtistsRequest { pub target_id: EntityId, pub source_ids: Vec<EntityId> }` and `MergeArtistsReport { pub target: Artist, pub merged_count: usize, pub aliases_added: usize, pub release_groups_moved: usize, pub recordings_moved: usize, pub external_ids_moved: usize }`.
   - Implement `LibraryService::merge_artists(&mut self, request: &MergeArtistsRequest) -> Result<MergeArtistsReport>` and `App::merge_artists(request)`.
   - Validation: `target_id` exists and is not deleted; `source_ids` non-empty, deduplicated, does not contain `target_id`, every source exists and is not deleted.
   - Inside a single SQLite transaction, using `LibraryService::put` / `delete` / `register_external_id` so CRDT cells are emitted:
     - Add each source's `name` as an `ArtistAlias` on `target_id` unless it matches `target.name` or an existing alias on `target_id` (case-insensitively).
     - Move each source's non-deleted aliases to `target_id` (or soft-delete duplicates).
     - Re-point all non-deleted `ReleaseGroup`s (`artist_id`) and `Recording`s (`artist_id`) from each source to `target_id`.
     - Copy non-deleted `ExternalId`s (`EntityKind::Artist`) from each source to `target_id` and soft-delete the old `ExternalId` rows.
     - Fill missing `mbid`, `sort_name`, `disambiguation` on `target` from sources (first non-empty wins); persist `target`.
     - Soft-delete each source `Artist`.

### Non-Goals
- Catalog artist search/enrichment (Task 002).
- Modifying audio files on disk during merge.
- CLI / HTTP / Desktop / FFI / UI wiring (Tasks 004–007).

## Acceptance Criteria & Edge Cases
- `allow_permission_refusal` unit test proves `PermissionDenied` and `Unsupported` succeed while `NotFound` / `InvalidInput` still fail; `work/thoughts/fix_write.md` is removed.
- `list_artist_summaries` counts only non-deleted releases under non-deleted release groups (artists with 0 releases return `release_count: 0`).
- `duplicate_artist_groups` detects `AC/DC` + `ACDC`, `The Beatles` + `Beatles`, `Simon & Garfunkel` + `Simon and Garfunkel`, shared MBIDs, and alias matches, and ignores deleted artists.
- `merge_artists` rejects empty `source_ids`, self-merge (`target_id` in `source_ids`), or missing/deleted IDs.
- Merging deduplicates aliases case-insensitively and preserves all releases, recordings, and external IDs.
- **CRDT sync test:** Two synced stores merge `ACDC` into `AC/DC` on node A, sync with node B, and node B converges with `ACDC` soft-deleted, `ACDC` added as alias on `AC/DC`, and all release groups/recordings/external IDs owned by `AC/DC`.

## Verification Commands
```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p dsot-core
```
