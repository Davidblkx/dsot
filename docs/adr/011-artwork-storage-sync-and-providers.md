# ADR 011: Content-Addressed Artwork Storage, P2P Sync, and Multi-Provider Acquisition

- **Status:** Accepted
- **Date:** 2027-01-02
- **Deciders:** David Pires

## Context

DSOT needs proper artwork support for **Releases (Editions)**—which also supply **Album (`ReleaseGroup`)** covers via the default edition—and **Artists**, without relying on embedded audio tags at runtime or repeatedly hitting external APIs from every device.

Key constraints:
1. **No binary blobs in SQLite / `sync_cells`:** Storing image bytes in `sync_cells` would bloat the database and slow CRDT sync. Metadata must stay lightweight in SQLite while binaries remain content-addressed on disk (consistent with [ADR 001](./001-sync-and-schema-evolution.md) and [ADR 004](./004-digital-files-and-storage-backends.md)).
2. **Embedded audio art is insufficient:** Physical-only catalog entries have no audio files, thin clients (Android / laptops) stream audio on demand without local audio copies, and embedded art is duplicated inconsistently across tracks.
3. **Cross-platform, cross-compile friendly image format:** DSOT builds for Linux (`x86_64`/`aarch64`), macOS, Windows, and Android (`arm64-v8a`/`armeabi-v7a`) and may add native desktop shells in the future. The stored image format must be universally supported and pure-Rust encodable without C codec cross-compilation headaches (such as `libwebp` on Android NDK).
4. **Album-first & virtual edition support:** Per [ADR 009](./009-album-first-library-model.md), `ReleaseGroup` represents an Album with a `default_release_id`, and virtual editions (`derived_from_release_id != NULL`) are `Release` rows sharing existing audio recordings. Users need to view/override covers per `Release` (including picking covers for virtual editions) while Albums automatically display their default release's cover.
5. **Additive schema evolution:** All new tables must stay within `schema_epoch = 1` so older devices continue syncing cleanly.

## Decision

### 1. Synced `artworks` Table (`009_artwork.sql`, `schema_epoch = 1`)

Add a single synced table `artworks` in additive migration `009_artwork.sql`:

- `Artwork`:
  - `id: EntityId` — **deterministic UUIDv5** derived from a fixed DSOT namespace UUID + `"{entity_kind}:{entity_id}"` so concurrent artwork assignments on two offline devices write to the exact same `row_id` and converge cleanly via cell-level LWW HLC with zero duplicate active covers per entity.
  - `entity_kind: ArtworkEntityKind` — lossless enum: `Release`, `Artist`, `Custom(String)`.
  - `entity_id: EntityId` — target `Release` or `Artist` ID.
  - `blake3: String` — 64-char lowercase hex BLAKE3 hash of the normalized image bytes.
  - `mime_type: String` — `"image/jpeg"`.
  - `width: u32`, `height: u32`, `byte_size: u64`.
  - `source: ArtworkSource` — lossless enum: `Embedded`, `Sidecar`, `Deezer`, `CoverArtArchive`, `Discogs`, `Manual`, `Inherited`, `Custom(String)`.
  - `updated_at_ms: i64`.
  - `deleted: bool`.

**Album (`ReleaseGroup`) cover resolution:**
- Covers attach directly to `Release` (not duplicated onto `ReleaseGroup`).
- An Album's effective cover resolves from `release_group.default_release_id` when set and carrying an artwork; otherwise it falls back deterministically to the album's sole or earliest non-deleted `Release` that has an artwork.
- Virtual editions (`derived_from_release_id != NULL`) are standard `Release` rows, so they get their own `Artwork` slot—defaulting to the catalog release's cover (or inheriting the source release's `blake3` with `source = Inherited`), and allowing the user to pick from sibling edition covers, online candidates, or a manual upload.

### 2. Normalized JPEG (Max 600×600, Quality 85) in `<data_dir>/covers/`

- **Normalization on ingest:** Using the pure-Rust `image` crate (`default-features = false, features = ["jpeg", "png", "webp"]`), DSOT decodes JPEG, PNG, and WebP inputs (enforcing size/dimension safety limits to prevent decompression bombs), resizes with Lanczos3 only if `width > 600 || height > 600` (preserving aspect ratio, never upscaling), composites alpha over white if needed, and encodes as **JPEG (quality 85)**.
  - Typical size is **40–75 KB** (~90 MB for 1,500 albums).
  - 100% pure-Rust build across all desktop and Android NDK targets.
  - Universally supported by Web, Android, Android Auto, native desktop toolkits (AppKit, GTK, WinUI), and future DAP/tag export without transcoding.
- **Dedicated content-addressed cover store (`<data_dir>/covers/<aa>/<blake3>`):**
  - Kept separate from the audio `BlobCache` (`<data_dir>/blobs/`) so `dsot file cache prune` never evicts album or artist artwork.
  - Content-addressed by `blake3`: identical covers shared across editions or virtual releases are stored once on disk.
  - Because paths are deterministic from `blake3`, no extra local SQLite index table is needed; orphan files no longer referenced by any active `artworks` row can be pruned cleanly on demand.

### 3. P2P Sync via Existing `iroh-blobs` + Optional S3 Fallback

- **Serving covers over `iroh-blobs`:** `network/blob_store.rs` checks both `LocalStorage` (audio volumes/cache) and `CoverStore` (`<data_dir>/covers/<aa>/<blake3>`) when answering `ExportBao` requests. No new network protocol or ALPN is required, and existing `PeerGuard` authentication applies automatically.
- **Eager P2P cover pull:** Because covers are tiny (~50 KB), devices automatically pull missing `artworks` blobs from online paired peers during `dsot sync` and after `NodeEvent::SyncCompleted` in `AutoSync` (with bounded concurrency and BLAKE3 verification). Once any device obtains a cover, paired devices never need to call external APIs for it.
- **Optional S3 mirror/fallback:** If a `managed` S3 backend with `auto_mirror` is configured, covers are also mirrored under `<prefix>covers/<aa>/<blake3>` and fetched from S3 as a fallback when no paired peer is online.

### 4. Offline-First & Free Multi-Provider Acquisition

- **Local sources (offline, zero API calls):**
  1. **Folder sidecars** during `file scan` / `file import`: case-insensitive `cover`, `folder`, `front`, `album`, `artwork` with `.jpg`/`.jpeg`/`.png`/`.webp`.
  2. **Embedded audio pictures** via `lofty`: read on demand from the first audio file of a coverless release (keeping normal `AudioProbe::read` fast with `read_cover_art(false)`).
- **Online providers (all 100% testable offline via configurable `base_url`):**
  1. **Deezer** (free, zero auth): deserialize `cover_xl`/`cover_big`/`cover_medium` on albums and `picture_xl`/`picture_big`/`picture_medium` on artists, plus `/artist/{id}` and `/search/artist`.
  2. **Cover Art Archive** (free, zero auth, `https://coverartarchive.org`): fetch `/release/{mbid}/front-500` (and `/release/{mbid}` for candidate listing) with fallback to `/release-group/{mbid}/front-500` using DSOT's configured `User-Agent`.
  3. **Discogs** (uses existing `DSOT_DISCOGS_TOKEN` when configured): deserialize `images` (`primary` preferred) on `/releases/{id}` and `/artists/{id}`, respecting Discogs' rate limiter and `User-Agent`.
- **Priority order:**
  - **Releases:** Already-synced cover → local sidecar → embedded tag → linked catalog provider (Deezer → Cover Art Archive → Discogs) → on-demand search fallback (Deezer → Discogs).
  - **Artists:** Already-synced cover → linked catalog provider (Deezer → Discogs) → on-demand Deezer artist search fallback.
  - Auto-fetch never overwrites an existing active artwork unless `force = true`; manual uploads/selections always win.

## Consequences

### Positive
- Zero binary bloat in SQLite / `sync_cells`; `schema_epoch = 1` preserved.
- Reuses existing `iroh-blobs` transport and `PeerGuard` auth—paired devices sync covers P2P without hitting external APIs again.
- Pure-Rust JPEG normalization at max 600×600 keeps storage small (~50 KB/cover) and avoids C `libwebp` cross-compile issues across Android NDK and desktop targets.
- Deterministic UUIDv5 IDs prevent duplicate active artworks when two offline devices fetch art for the same release or artist.
- Cleanly supports Albums (via default release), Editions, Virtual Editions (with candidate picker), and Artists.

### Negative / Trade-offs
- Storing normalized JPEG instead of original lossless PNG/WebP discards transparency (composited onto white) and resolutions above 600px; acceptable for album/artist artwork in a personal music library.
- Eager P2P cover sync stores all library covers locally on every synced device (~90 MB per 1,500 albums), which is small enough for modern phones and desktops; an optional opt-out flag can be added later if ever needed.
