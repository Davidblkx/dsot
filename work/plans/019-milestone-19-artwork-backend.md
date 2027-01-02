# Plan 019: Milestone 19 — Album, Edition & Artist Artwork Backend

- **Status:** Approved
- **Tasks:** [work/tasks/m19/index.md](../tasks/m19/index.md)
- **References:**
  - [ADR 001: Sync and Schema Evolution](../../docs/adr/001-sync-and-schema-evolution.md)
  - [ADR 004: Digital Audio Files and Storage Backends](../../docs/adr/004-digital-files-and-storage-backends.md)
  - [ADR 006: Multi-Provider Catalog and External IDs](../../docs/adr/006-multi-provider-catalog-and-external-ids.md)
  - [ADR 009: Album-First Library Model](../../docs/adr/009-album-first-library-model.md)
  - [ADR 011: Content-Addressed Artwork Storage, P2P Sync, and Multi-Provider Acquisition](../../docs/adr/011-artwork-storage-sync-and-providers.md)

## Goal

Build complete, production-ready **backend support** for **Release (Edition)**, **Album (`ReleaseGroup` via default edition)**, **Virtual Edition**, and **Artist** artwork across `dsot-core`, `dsot-cli` (CLI + HTTP REST API), and `dsot-ffi` (UniFFI):

1. **Content-addressed local cover store (`<data_dir>/covers/<aa>/<blake3>`):** Normalized **JPEG (quality 85, max 600×600, aspect ratio preserved, never upscaled)** using pure-Rust `image` decoding (JPEG/PNG/WebP), completely separate from the audio `BlobCache` so audio cache pruning never evicts artwork.
2. **CRDT-synced `artworks` metadata (`009_artwork.sql`, `schema_epoch = 1`):** Deterministic UUIDv5 IDs per `(entity_kind, entity_id)` so concurrent offline fetches converge cleanly via LWW HLC.
3. **Eager P2P cover sync over existing `iroh-blobs` (+ optional S3 mirror/fallback):** Once any device obtains a cover, paired devices pull it over `iroh-blobs` without ever calling external APIs again.
4. **Offline-first + free multi-provider acquisition:** Local sidecars (`cover.jpg`, `folder.jpg`, `front.*`) and embedded tags (`lofty`) first; then **Deezer** (free, zero auth — releases & artists), **Cover Art Archive** (free, zero auth — releases & release groups by MBID), and **Discogs** (when `DSOT_DISCOGS_TOKEN` is configured — releases & artists); plus manual upload/URL/hash selection.
5. **Virtual edition cover picking & Album cover resolution:** Albums resolve their cover from `default_release_id` (falling back to sole/earliest release with art); virtual editions get their own `Release` artwork slot with candidate-listing APIs (sibling editions + catalog candidates) so future UIs can build a visual cover picker immediately.
6. **Full backend exposure:** CLI commands (`dsot artwork ...`), HTTP REST endpoints (including immutable `GET /api/v1/artwork/{blake3}`), and UniFFI bindings (`dsot-ffi`), plus `cover_blake3` on existing album/release/artist summary/detail payloads.

### Explicit Non-Goals
- **Web, Desktop, or Android UI changes** (deferred to a dedicated UI milestone after this backend lands).
- **Writing `cover.jpg` to managed music folders or DAPs** during `file organize` / `sync-to` (kept strictly in `<data_dir>/covers/` for now).
- **Embedding artwork back into audio files** via `lofty` tag writing.

---

## Phase 1: Schema (`009_artwork.sql`), Domain Model & Content-Addressed Cover Store (`crates/core`)

**Modules:**
- `Cargo.toml` & `crates/core/Cargo.toml`: add `image = { version = "0.25", default-features = false, features = ["jpeg", "png", "webp"] }`.
- `crates/core/src/storage/sql/009_artwork.sql` *(new)* + `storage/migrations.rs`
- `crates/core/src/model/artwork.rs` *(new)* + `model/mod.rs`
- `crates/core/src/storage/entities/artwork.rs` *(new)* + `storage/entities/mod.rs`
- `crates/core/src/storage/artwork.rs` *(new)* + `storage/albums.rs` + `storage/artists.rs`
- `crates/core/src/artwork/mod.rs`, `normalize.rs`, `store.rs` *(new)*

### 1.1 Additive Schema (`009_artwork.sql`, `schema_epoch = 1`)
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
- **Deterministic `EntityId`:** `Artwork::deterministic_id(kind, entity_id)` computes UUIDv5 from a fixed `ARTWORK_NAMESPACE` + `"{kind}:{entity_id}"`.
- **Album (`ReleaseGroup`) cover resolution:** Helper `resolve_release_group_artwork(release_group_id)`:
  1. If `default_release_id` is set and has an active `Artwork`, return it.
  2. Otherwise return the active `Artwork` of the album's earliest non-deleted `Release` (by `year`, `id`) that has one.
- **DTO enrichment:** Add `cover_blake3: Option<String>` to `AlbumSummary`, `AlbumDetail`, `ReleaseSummary` / `EditionSummary`, `ArtistSummary`, and `ArtistDetail` (zero N+1 queries via `LEFT JOIN` or batched map lookup).

### 1.2 Image Normalization (`artwork/normalize.rs`)
- Safety guards: reject raw input > **25 MiB** or decoded dimensions > **10,000 × 10,000** (before full pixel allocation using `image::ImageReader::with_guessed_format` + `into_dimensions()`).
- Decode JPEG, PNG, or WebP.
- Composite RGBA/LA onto white (`#FFFFFF`) when converting to RGB8 so transparent PNGs never turn into garbled black artifacts.
- Resize with `FilterType::Lanczos3` only when `width > 600 || height > 600`, preserving aspect ratio (never upscaling).
- Encode as JPEG quality **85** and compute `blake3` hash + final `(width, height, byte_size)`.

### 1.3 Content-Addressed Cover Store (`artwork/store.rs`)
- Root: `<data_dir>/covers/<aa>/<blake3>` (where `<aa>` is the first 2 hex chars of `blake3`).
- Atomic writes via `<data_dir>/covers/.tmp/<uuid>` → rename (validating `blake3` matches on peer/S3 downloads).
- Methods: `path(&self, blake3)`, `has(&self, blake3)`, `read(&self, blake3)`, `put_normalized(&self, bytes)`, `put_verified(&self, blake3, expected_size, bytes)`, `prune_orphans(&self, referenced_hashes)`.
- Completely independent of `BlobCache` (`<data_dir>/blobs/`), so audio cache pruning never deletes artwork.

---

## Phase 2: P2P Sync via `iroh-blobs` & Optional S3 Mirror/Fallback (`crates/core`)

**Modules:**
- `crates/core/src/network/blob_store.rs` & `network/blobs.rs`
- `crates/core/src/artwork/sync.rs` *(new)*
- `crates/core/src/app/auto_sync.rs` & `app/devices.rs`
- `crates/core/src/files/s3.rs` / `files/mirror.rs` (optional cover mirroring under `<prefix>covers/<aa>/<blake3>`)

### 2.1 Serving Covers over `iroh-blobs`
- Extend `blob_store::export` (passing `CoverStore` alongside `LocalStorage`) so when a peer requests a `Hash`:
  1. Look up in `LocalStorage::copies(&hash)` (audio volumes + cache).
  2. If not found, check `CoverStore::path(&hash)` and serve it directly if present!
- Zero new ALPNs, zero protocol changes, existing `PeerGuard` enforcement applies automatically.

### 2.2 Eager P2P Cover Pull + S3 Fallback
- `sync_missing_artwork()` queries all distinct `blake3` hashes from active `artworks` rows that are missing from `CoverStore`.
- For each missing hash (bounded concurrency, e.g. 4 in flight):
  1. Try online paired peers via `iroh-blobs` (`get_blob` directly into `CoverStore::put_verified`, verifying both `blake3` and `byte_size`).
  2. If no peer has it and S3 backends are configured, try fetching `<prefix>covers/<aa>/<blake3>` from S3 in priority order.
- Triggered automatically (non-blocking) after `NodeEvent::SyncCompleted` in `AutoSync` and at the end of explicit `App::sync_network()`.
- When `auto_mirror` is enabled on a `managed` S3 backend, newly ingested covers are also mirrored to `<prefix>covers/<aa>/<blake3>` so offline-peer devices can still fetch them from S3.

---

## Phase 3: Local Extraction & Multi-Provider Online Fetching (`crates/core`)

**Modules:**
- `crates/core/src/artwork/local.rs` *(new)* — folder sidecar discovery + on-demand `lofty` embedded cover extraction
- `crates/core/src/artwork/cover_art_archive.rs` *(new)* — Cover Art Archive client (`https://coverartarchive.org`, configurable `base_url` for offline tests)
- `crates/core/src/artwork/providers.rs` *(new)* — candidate discovery & download orchestrator
- `crates/core/src/catalog/deezer/` — deserialize `cover_xl`/`cover_big`/`cover_medium` on `Album`, `picture_xl`/`picture_big`/`picture_medium` on `Artist`, and add `/artist/{id}` + `/search/artist`
- `crates/core/src/catalog/discogs/` — deserialize `images` (`type`, `uri`, `width`, `height`) on `Release` and `Artist`
- `crates/core/src/files/scanner.rs`, `files/importer/`, `catalog/import.rs`, `app/editions.rs` — automatic cover hook during scan, import, catalog import, and virtual edition creation

### 3.1 Local Extraction (`artwork/local.rs`)
- **Sidecar scan:** Given a release's folder, look for stems `cover`, `folder`, `front`, `album`, `artwork` (case-insensitive) with extensions `.jpg`, `.jpeg`, `.png`, `.webp`.
- **Embedded art (`lofty`):** Open the first local audio file of a coverless release with `ParseOptions::new().read_cover_art(true)` and prefer `PictureType::CoverFront`, falling back to the first embedded picture. Normal `AudioProbe::read` stays fast (`read_cover_art(false)`).

### 3.2 Online Providers & Candidate Discovery
- **`ArtworkCandidate` struct:**
  - `source: ArtworkSource` (`Inherited` / `Sidecar` / `Embedded` / `Deezer` / `CoverArtArchive` / `Discogs`)
  - `label: String` (e.g. `"Sibling edition: 2009 Remaster"`, `"Deezer (1000×1000)"`, `"Cover Art Archive (Front)"`, `"Discogs (Primary)"`)
  - `blake3: Option<String>` (present for sibling/local covers—selectable instantly with zero download!)
  - `url: Option<String>` (present for online candidates)
  - `width: Option<u32>`, `height: Option<u32>`
- **Acquisition order:**
  - **Release:** Skip if active artwork exists (unless `force = true`) → Local sidecar → Embedded tag → Linked provider IDs (`deezer` → `musicbrainz` via Cover Art Archive → `discogs` if token configured) → On-demand search fallback (`deezer` → `discogs`).
  - **Artist:** Skip if active artwork exists (unless `force = true`) → Linked provider IDs (`deezer` → `discogs`) → On-demand Deezer artist search fallback.
- **Virtual edition creation (`app/editions.rs`):**
  - Accepts optional `cover_choice: Option<CoverChoice>` (`UseHash(blake3)` | `FetchUrl(url)` | `UploadBytes(bytes)` | `InheritSource`).
  - Defaults to fetching the target catalog edition's cover if available, falling back to inheriting the source release's cover (`source = Inherited`).
- **Rate-limit & resilience:**
  - Cover Art Archive uses DSOT's `User-Agent` and polite retry on `429`/`5xx`; `404` is treated cleanly as "no cover available" (not an error).
  - Deezer and Discogs image fetches reuse their respective pacing/headers; image download errors never abort an audio import or file scan (logged as warnings and skipped cleanly).

---

## Phase 4: `App` API, CLI Commands, HTTP REST API & UniFFI Bindings

**Modules:**
- `crates/core/src/app/artwork.rs` *(new)* + `app/mod.rs`
- `apps/cli/src/commands/artwork.rs` *(new)* + `commands/mod.rs`
- `apps/cli/src/http/artwork.rs` *(new)* + `http/mod.rs` + `http/albums.rs` + `http/artists.rs`
- `crates/ffi/src/artwork.rs` *(new)* + `ffi/src/{lib,app,records,albums,artists,editions}.rs`

### 4.1 `App` Public Methods (`crates/core/src/app/artwork.rs`)
- `get_artwork(kind, entity_id)` / `resolve_album_artwork(release_group_id)`
- `artwork_path(blake3)` / `read_artwork_bytes(blake3)`
- `set_artwork_from_bytes(kind, entity_id, bytes)`
- `set_artwork_from_url(kind, entity_id, url)`
- `set_artwork_from_hash(kind, entity_id, blake3)` *(for virtual edition cover picking / sibling reuse)*
- `remove_artwork(kind, entity_id)`
- `list_artwork_candidates(kind, entity_id)`
- `fetch_artwork(kind, entity_id, force)`
- `fetch_missing_artwork(options)` *(bulk backfill for releases and/or artists, with `TaskProgress` reporting)*
- `sync_missing_artwork()` & `prune_orphan_artwork()`

### 4.2 CLI (`apps/cli/src/commands/artwork.rs`)
- `dsot artwork show <release|album|artist> <ID>`
- `dsot artwork set <release|artist> <ID> (--file <PATH> | --url <URL> | --hash <BLAKE3>)`
- `dsot artwork remove <release|artist> <ID>`
- `dsot artwork candidates <release|artist> <ID>`
- `dsot artwork fetch <release|artist> <ID> [--force]`
- `dsot artwork fetch-missing [--releases] [--artists] [--limit N]`
- `dsot artwork sync`
- `dsot artwork prune`
- All commands support `--json`.

### 4.3 HTTP REST API (`apps/cli/src/http/artwork.rs`)
- `GET /api/v1/artwork/{blake3}` — streams the JPEG with `Content-Type: image/jpeg`, `ETag: "{blake3}"`, `Cache-Control: public, max-age=31536000, immutable`, and `304 Not Modified` on `If-None-Match` hit.
- `GET /api/v1/releases/{id}/artwork` / `PUT` (multipart/raw image bytes or JSON `{ url | blake3 }`) / `DELETE`
- `GET /api/v1/releases/{id}/artwork/candidates`
- `POST /api/v1/releases/{id}/artwork/fetch` (`{ force?: bool }`)
- `GET /api/v1/artists/{id}/artwork` / `PUT` / `DELETE`
- `GET /api/v1/artists/{id}/artwork/candidates`
- `POST /api/v1/artists/{id}/artwork/fetch` (`{ force?: bool }`)
- `POST /api/v1/artwork/fetch-missing` (spawns background `TaskManager` job)
- `POST /api/v1/artwork/sync` & `POST /api/v1/artwork/prune`
- Existing `/api/v1/albums`, `/api/v1/albums/{id}`, `/api/v1/releases/{id}`, `/api/v1/artists`, `/api/v1/artists/{id}` include `cover_blake3`.

### 4.4 UniFFI (`crates/ffi/src/artwork.rs`)
- Expose `FfiArtwork`, `FfiArtworkEntityKind`, `FfiArtworkCandidate`, `FfiArtworkFetchReport`, `FfiArtworkSyncReport`, `FfiArtworkPruneReport`.
- Expose methods on `DsotApp`: `artwork_path(blake3)`, `get_artwork`, `resolve_album_artwork`, `set_artwork_bytes`, `set_artwork_url`, `set_artwork_hash`, `remove_artwork`, `list_artwork_candidates`, `fetch_artwork`, `fetch_missing_artwork`, `sync_missing_artwork`, `prune_orphan_artwork`.
- Add `cover_blake3: Option<String>` to `FfiAlbumSummary`, `FfiAlbumDetail`, `FfiEditionSummary`, `FfiArtistSummary`, `FfiArtistDetail` (and optional `cover_choice` to virtual edition creation).

---

## Verification Matrix

1. **Normalization & Cover Store:** Unit tests verifying JPEG/PNG/WebP decoding, RGBA→RGB white compositing, downscaling >600px (preserving aspect ratio), no upscaling <600px, decompression-bomb rejection (>25 MiB / >10k px), atomic writes, BLAKE3 verification, and orphan pruning (confirming `BlobCache::prune` never touches `<data_dir>/covers/`).
2. **Schema & CRDT Sync:** Migration `009_artwork.sql` tests, deterministic UUIDv5 convergence when two devices set artwork concurrently offline, album cover resolution (default release → fallback release), virtual edition cover inheritance & override.
3. **2-Node Iroh P2P Cover Sync:** Integration test where Device A ingests a release & artist cover → Device B syncs → Device B automatically pulls both cover blobs over `iroh-blobs` and verifies bytes on disk with zero external HTTP calls!
4. **Offline Provider & Local Extraction Tests:** Mock-HTTP tests for Deezer (album + artist), Cover Art Archive (release + release-group fallback + 404 handling), and Discogs (release + artist + rate-limit headers), plus sidecar (`cover.jpg`/`folder.png`) and `lofty` embedded cover extraction tests.
5. **CLI, HTTP API & FFI:** Integration tests for `dsot artwork ...`, HTTP `GET /api/v1/artwork/{blake3}` (including `ETag`/`304`), upload/URL/hash `PUT`, candidate listing, and FFI unit tests + `cargo test --workspace` + `cargo clippy --workspace --all-targets -- -D warnings` + `cargo fmt --all --check`.

---

## Proposed Task Breakdown (`work/tasks/m19/` — After Plan Approval)

1. `001-artwork-schema-model-and-cover-store.md` — `image` dependency, migration `009_artwork.sql`, deterministic UUIDv5 `Artwork` CRDT entity, album cover resolution, pure-Rust JPEG normalizer (max 600×600 q85), and `<data_dir>/covers/` `CoverStore`.
2. `002-p2p-artwork-sync-and-s3-fallback.md` — `iroh-blobs` `blob_store` integration for `CoverStore`, eager P2P cover pull in `AutoSync` & `sync_network`, optional S3 cover mirroring/fallback, orphan pruning, and 2-node Iroh integration tests.
3. `003-local-extraction-and-online-providers.md` — Sidecar + on-demand `lofty` embedded cover extraction, Deezer album/artist image fields & artist search, Cover Art Archive client, Discogs release/artist images, candidate discovery, and hooks in scan/import/virtual editions.
4. `004-app-cli-http-and-ffi-artwork-api.md` — `App` artwork facade, `dsot artwork` CLI commands, `/api/v1/artwork/...` HTTP endpoints (with immutable `ETag` caching), `cover_blake3` on album/release/artist DTOs, and `dsot-ffi` UniFFI bindings + full verification suite.
