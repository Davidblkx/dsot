# Task 001: Artwork Schema (`009_artwork.sql`), CRDT Model, Normalizer & Cover Store (`crates/core`)

- **Index:** [work/tasks/m19/index.md](./index.md)
- **Parent Plan:** [Plan 019](../../plans/019-milestone-19-artwork-backend.md)
- **Depends On:** None

## Scope

### In Scope
1. **Pure-Rust `image` dependency (`Cargo.toml`, `crates/core/Cargo.toml`):**
   - Add `image = { version = "0.25", default-features = false, features = ["jpeg", "png", "webp"] }` to workspace dependencies and `crates/core/Cargo.toml`.
2. **Additive SQLite migration (`crates/core/src/storage/sql/009_artwork.sql` *(new)* + `storage/migrations.rs`):**
   - Keep `schema_epoch = 1`!
   - Create `artworks` table:
     ```sql
     CREATE TABLE artworks (
         seq INTEGER PRIMARY KEY,
         id BLOB NOT NULL UNIQUE,
         entity_kind TEXT NOT NULL,
         entity_id BLOB NOT NULL,
         blake3 TEXT NOT NULL,
         mime_type TEXT NOT NULL,
         width INTEGER NOT NULL,
         height INTEGER NOT NULL,
         byte_size INTEGER NOT NULL,
         source TEXT NOT NULL,
         updated_at_ms INTEGER NOT NULL,
         deleted INTEGER NOT NULL DEFAULT 0
     ) STRICT;
     CREATE INDEX idx_artworks_entity ON artworks (entity_kind, entity_id);
     CREATE INDEX idx_artworks_blake3 ON artworks (blake3);
     ```
3. **`Artwork` model & CRDT projection (`crates/core/src/model/artwork.rs` *(new)*, `model/mod.rs`, `storage/entities/artwork.rs` *(new)*, `storage/entities/mod.rs`):**
   - Lossless enums `ArtworkEntityKind` (`Release`, `Artist`, `Custom(String)`) and `ArtworkSource` (`Embedded`, `Sidecar`, `Deezer`, `CoverArtArchive`, `Discogs`, `Manual`, `Inherited`, `Custom(String)`).
   - `Artwork` struct with deterministic UUIDv5 helper `Artwork::id_for(kind: &ArtworkEntityKind, entity_id: EntityId) -> EntityId` (fixed DSOT artwork namespace UUID + `"{kind}:{entity_id}"`) so concurrent offline writes on two devices converge cleanly via LWW HLC.
   - Register `Artwork` in `storage/entities/mod.rs` (`projectors()`).
4. **Storage queries & album cover resolution (`crates/core/src/storage/artwork.rs` *(new)*, `storage/library.rs`, `storage/albums.rs`, `storage/artists.rs`):**
   - CRUD helpers on `LibraryService`: `save_artwork`, `get_artwork(kind, entity_id)`, `remove_artwork(kind, entity_id)`, `active_artwork_hashes()`, `artworks_for_release_group(release_group_id)`.
   - Album cover resolution helper `resolve_release_group_artwork(release_group_id)`:
     1. If `release_group.default_release_id` is set and has an active `Artwork`, return it.
     2. Otherwise return the active `Artwork` of the album's earliest non-deleted `Release` (ordered deterministically by `year`, `id`) that has one.
   - Add `cover_blake3: Option<String>` to `AlbumSummary`, `AlbumDetail`, `EditionSummary` / release detail DTOs, `ArtistSummary`, and `ArtistDetail` (batched / joined cleanly with zero N+1 queries).
5. **Pure-Rust image normalizer (`crates/core/src/artwork/normalize.rs` *(new)*):**
   - Reject raw inputs > 25 MiB (`MAX_INPUT_BYTES`) and images with dimensions > 10,000×10,000 (`MAX_INPUT_DIMENSION`) before allocating full pixel buffers.
   - Decode JPEG, PNG, or WebP via `image::ImageReader`.
   - Composite RGBA/LA alpha channels over white (`#FFFFFF`) into `RgbImage`.
   - Downscale with `FilterType::Lanczos3` only if `width > 600 || height > 600`, preserving aspect ratio and **never upscaling** smaller images.
   - Encode as JPEG (quality 85), returning `NormalizedImage { bytes, blake3, mime_type: "image/jpeg", width, height, byte_size }`.
6. **Content-addressed `CoverStore` (`crates/core/src/artwork/store.rs` *(new)*, `crates/core/src/artwork/mod.rs` *(new)*):**
   - Root directory: `<data_dir>/covers/` with layout `<aa>/<blake3>` (`&blake3[..2]`).
   - Atomic writes via `<data_dir>/covers/.tmp/<uuid>` → rename, plus stale `.tmp` cleanup.
   - Methods: `path(blake3)`, `has(blake3)`, `read(blake3)`, `put_normalized(raw_bytes) -> Result<NormalizedImage>`, `put_verified(blake3, expected_size, bytes) -> Result<PathBuf>`, `prune_orphans(referenced: &HashSet<String>) -> Result<PruneReport>`.
   - Completely separate from `BlobCache` (`<data_dir>/blobs/`) so `BlobCache::prune` never touches covers.

### Non-Goals
- P2P `iroh-blobs` serving/pulling or S3 mirroring (Task 002).
- Local sidecar/embedded extraction or online API providers (Task 003).
- CLI, HTTP, or FFI endpoints (Task 004).

## Acceptance Criteria & Edge Cases
- Migration `009_artwork.sql` applies cleanly on both fresh and upgraded M18 databases (`schema_epoch = 1` preserved).
- Concurrent `save_artwork` for the same `(Release, id)` or `(Artist, id)` on two independent stores converges to a single active row after cell merge.
- Normalizer tests cover:
  - 1200×1200 JPEG → 600×600 JPEG
  - 1200×600 non-square PNG with alpha → 600×300 opaque JPEG (alpha composited over white)
  - 300×300 WebP → stays 300×300 JPEG (never upscaled)
  - Corrupt bytes, >25 MiB payload, and >10,000px dimension header → clean `DsotError` (no panic)
- `CoverStore::put_verified` rejects mismatched `blake3` or `byte_size` and leaves no partial file behind.
- `CoverStore::prune_orphans` removes only unreferenced files and leaves active covers untouched; `BlobCache::prune(0)` never removes files in `<data_dir>/covers/`.
- Album cover resolution returns `default_release_id`'s cover when set, and falls back deterministically to the earliest release with artwork when unset or when the default release lacks art.

## Verification Commands
```bash
cargo fmt --all --check
cargo clippy -p dsot-core --all-targets -- -D warnings
cargo test -p dsot-core
```
