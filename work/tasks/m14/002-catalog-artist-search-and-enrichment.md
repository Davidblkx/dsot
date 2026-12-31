# Task 002: Catalog Artist Search, Lookup & Enrichment (`crates/core`)

- **Index:** [work/tasks/m14/index.md](./index.md)
- **Parent Plan:** [Plan 014](../../plans/014-milestone-14-artist-aggregator-library-polish.md)
- **Depends On:** [Task 001](./001-acl-safe-writes-and-artist-aggregator-core.md)

## Scope

### In Scope
1. **Catalog artist models & `CatalogProvider` methods (`crates/core/src/catalog/`):**
   - Add `CatalogArtistSummary` (`provider`, `external_id`, `mbid`, `name`, `sort_name`, `disambiguation`) and `CatalogArtistDetails` (`provider`, `external_id`, `mbid`, `name`, `sort_name`, `disambiguation`, `aliases: Vec<String>`).
   - Add `search_artists(&self, query: &str, limit: u32)` and `lookup_artist(&self, external_id: &str)` to `CatalogProvider` and implement across all 3 providers:
     - **MusicBrainz (`musicbrainz.rs` + `crates/music_brainz` if needed):** Search artists via rate-limited `music_brainz` client (`GET /ws/2/artist?query=...&limit=...&fmt=json`) and lookup (`GET /ws/2/artist/{mbid}?inc=aliases&fmt=json`) returning `mbid`, `name`, `sort_name`, `disambiguation`, and `aliases`.
     - **Deezer (`deezer.rs`):** `GET /search/artist?q=...&limit=...` and `GET /artist/{id}` returning `external_id` and `name`.
     - **Discogs (`discogs.rs`):** `GET /database/search?type=artist&q=...&per_page=...` and `GET /artists/{id}` returning `external_id`, `name`, and `namevariations` as `aliases`.
2. **`ProviderChain` & `App` orchestration (`crates/core/src/catalog/chain.rs`, `crates/core/src/app/artists.rs` / `catalog.rs`):**
   - `CatalogArtistSearchRequest { pub query: String, pub provider: Option<String>, pub limit: Option<u32> }`
   - `CatalogArtistSearchReport { pub results: Vec<CatalogArtistSummary>, pub errors: Vec<ProviderProblem> }`
   - `App::search_catalog_artists(request) -> Result<CatalogArtistSearchReport>` (queries configured providers or the named provider, collecting partial results + provider errors cleanly like `search_catalog`).
   - `App::lookup_catalog_artist(provider: &str, external_id: &str) -> Result<CatalogArtistDetails>`.
3. **Artist enrichment (`App::enrich_artist`):**
   - `EnrichArtistRequest`:
     - `pub artist_id: EntityId`
     - `pub name: Option<String>`
     - `pub sort_name: Option<String>`
     - `pub disambiguation: Option<String>`
     - `pub mbid: Option<Mbid>`
     - `pub add_aliases: Vec<String>`
     - `pub external_id: Option<ExternalIdInput>` (`provider: String`, `external_id: String`)
   - `EnrichArtistReport { pub artist: Artist, pub aliases_added: usize, pub external_id_added: bool }`.
   - Applies only the provided `Some(...)` fields, deduplicates `add_aliases` case-insensitively against `artist.name` and existing aliases, registers `external_id` if provided, and persists via `LibraryService` (CRDT-safe).

### Non-Goals
- Automatic un-previewed bulk enrichment of all artists.
- CLI / HTTP / Desktop / FFI / UI wiring (Tasks 004–007).

## Acceptance Criteria & Edge Cases
- All 3 providers (MusicBrainz, Deezer, Discogs) have offline unit/integration tests using local mock HTTP servers (zero live internet requests).
- MusicBrainz requests go exclusively through `music_brainz`'s shared rate-limited HTTP client.
- If one provider fails (e.g. Discogs missing token or MusicBrainz 503), `search_catalog_artists` still returns hits from healthy providers plus the error in `errors`.
- `enrich_artist` rejects missing/deleted `artist_id`, ignores blank/duplicate aliases, and updates only explicitly supplied fields so callers/UIs can preview and selectively apply empty or overwritten fields.

## Verification Commands
```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p music_brainz -p dsot-core
```
