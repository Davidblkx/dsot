# Task 003: Local Extraction, Multi-Provider Artwork Fetchers & Import/Edition Hooks (`crates/core`)

- **Index:** [work/tasks/m19/index.md](./index.md)
- **Parent Plan:** [Plan 019](../../plans/019-milestone-19-artwork-backend.md)
- **Depends On:** [001-artwork-schema-model-and-cover-store.md](./001-artwork-schema-model-and-cover-store.md)

## Scope

### In Scope
1. **Local artwork extraction (`crates/core/src/artwork/local.rs` *(new)*):**
   - **Sidecar discovery:** Given a directory, find the highest-priority sidecar image matching stems `cover`, `folder`, `front`, `album`, `artwork` (case-insensitive) and extensions `.jpg`, `.jpeg`, `.png`, `.webp`.
   - **On-demand embedded extraction (`lofty`):** Open an audio file with `ParseOptions::new().read_cover_art(true)` and extract `PictureType::CoverFront` (falling back to the first picture). Keep `AudioProbe::read` using `read_cover_art(false)` so routine scanning stays fast.
2. **Online artwork providers (100% offline-testable via configurable `base_url`):**
   - **Deezer (`crates/core/src/catalog/deezer/`):**
     - Deserialize `cover_xl`, `cover_big`, `cover_medium` on `Album` and `picture_xl`, `picture_big`, `picture_medium` on `Artist`.
     - Add artist fetch (`/artist/{id}`) and artist search (`/search/artist?q=...`) helpers reusing Deezer's existing rate limiter and retry/backoff logic.
   - **Cover Art Archive (`crates/core/src/artwork/cover_art_archive.rs` *(new)*):**
     - Client with configurable `base_url` (default `https://coverartarchive.org`) and configured `User-Agent`.
     - `fetch_release_front(mbid)` (`/release/{mbid}/front-500`), `fetch_release_group_front(mbid)` (`/release-group/{mbid}/front-500`), and `list_release_candidates(mbid)` (`/release/{mbid}` JSON).
     - Treat HTTP `404` as `Ok(None)` (no cover available), retry politely on `429`/`5xx`.
   - **Discogs (`crates/core/src/catalog/discogs/`):**
     - Deserialize `images: Vec<DiscogsImage>` (`type`, `uri`, `width`, `height`) on `Release` and `Artist` responses (preferring `type == "primary"`).
     - Add artist fetch (`/artists/{id}`) helper using existing Discogs auth token, `User-Agent`, and rate limiter.
     - Download image bytes with DSOT's `User-Agent` header.
3. **Orchestrator & candidate discovery (`crates/core/src/artwork/providers.rs` *(new)*):**
   - `ArtworkCandidate { source, label, blake3: Option<String>, url: Option<String>, width: Option<u32>, height: Option<u32> }`.
   - `list_candidates_for_release(release_id)`:
     - Sibling releases in the same `ReleaseGroup` that already have an active artwork (instant, `blake3: Some(...)`, `source: Inherited`).
     - Local sidecar/embedded candidates if local audio files exist for the release.
     - Online candidates from linked providers (Deezer, Cover Art Archive by MBID, Discogs if token configured).
   - `list_candidates_for_artist(artist_id)`:
     - Online candidates from linked providers (Deezer, Discogs if token configured) + Deezer artist search fallback.
   - `fetch_release_artwork(release_id, force)` & `fetch_artist_artwork(artist_id, force)`:
     - Never overwrite an existing active artwork when `force == false`.
     - Release priority: local sidecar → embedded tag → linked provider (Deezer → Cover Art Archive → Discogs) → on-demand search fallback (Deezer → Discogs).
     - Artist priority: linked provider (Deezer → Discogs) → on-demand Deezer artist search fallback.
4. **Automatic hooks in scan, import & virtual editions:**
   - `files/scanner.rs` & `files/importer/`: after linking/importing a release that has no artwork yet, extract local sidecar/embedded art (and during online catalog import, download the matched provider's cover if available). Failures log a warning and never abort the scan/import.
   - `app/editions.rs`: extend virtual edition creation with optional `cover_choice: Option<CoverChoice>` (`UseHash(String)` | `FetchUrl(String)` | `UploadBytes(Vec<u8>)` | `InheritSource`). Default behavior: fetch target catalog edition cover if available, else inherit source release's cover (`source = Inherited`).

### Non-Goals
- P2P sync / S3 mirroring (Task 002).
- CLI, HTTP, or FFI exposure (Task 004).
- Writing `cover.jpg` back to music folders or embedding tags into audio files.

## Acceptance Criteria & Edge Cases
- Sidecar tests verify case-insensitive priority (`cover.jpg` / `Folder.PNG` / `front.webp`) and ignore non-image files.
- Embedded extraction test reads a fixture MP3/FLAC with an embedded `CoverFront` picture and normalizes it into `CoverStore`.
- Mock-HTTP tests verify:
  - Deezer album (`cover_xl`/`cover_big`) and artist (`picture_xl`/`picture_big` + `/search/artist`) fetching.
  - Cover Art Archive release front fetch, `404` → release-group fallback, and both `404` → clean `Ok(None)`.
  - Discogs release & artist `primary` image selection (and clean skip when no token is configured).
- `fetch_*_artwork(..., force: false)` leaves existing manual/synced artwork untouched; `force: true` replaces it.
- Virtual edition creation supports picking a sibling edition's `blake3`, a candidate URL, uploaded bytes, or inheriting the source release's cover without duplicating image files on disk.
- Network errors during cover fetch during `file import` / `catalog import` never fail the import itself.

## Verification Commands
```bash
cargo fmt --all --check
cargo clippy -p dsot-core --all-targets -- -D warnings
cargo test -p dsot-core
```
