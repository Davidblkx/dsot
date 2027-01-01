# Task 002: Album Discography Sections, Composers, Catalog Group Releases & Virtual Editions (`crates/core`)

- **Index:** [work/tasks/m16/index.md](./index.md)
- **Parent Plan:** [Plan 016](../../plans/016-milestone-16-album-first-library-model.md)
- **ADR:** [ADR 009: Album-First Library Model, Virtual Editions, and Composers](../../../docs/adr/009-album-first-library-model.md)
- **Depends On:** [Task 001](./001-schema-models-and-crdt-sync.md)

## Scope

### In Scope
1. **Album summaries, default edition & discography grouping (`crates/core/src/storage/albums.rs` *(new)*, `crates/core/src/app/`):**
   - `AlbumSummary`: `#[serde(flatten)] pub release_group: ReleaseGroup`, `pub artist_name: String`, `pub release_count: usize`, `pub effective_release_id: Option<EntityId>` (valid non-deleted `default_release_id`, else sole release ID when `release_count == 1`, else `None`), `pub effective_year: Option<i32>` (`first_release_year` or earliest non-deleted release's 4-digit year), `pub composers: Vec<Composer>`.
   - `App::list_albums(&self) -> Result<Vec<AlbumSummary>>` (single/batched SQL queries, zero N+1).
   - `ArtistDiscography` (or fields on `ArtistDetails`):
     - `albums` (studio `Album`), `live_albums` (`Live`), `eps_and_singles` (`Ep`, `Single`), `compilations_and_soundtracks` (`Compilation`, `Soundtrack`, `Broadcast`, `Other`, `Unknown`), and `appears_on` (union of `release_group_contributors` + albums where a non-deleted track's recording has `recording.artist_id == Some(artist_id)` while `release_group.artist_id != artist_id`), sorted by `effective_year` then title.
   - `App::update_release_group(id, ReleaseGroupPatch)` supporting `title`, `primary_type`, `first_release_year` (with ability to clear), and `default_release_id` (validated to belong to that `release_group`, or cleared).
   - `App::add_album_contributor(release_group_id, artist_id)` & `App::remove_album_contributor(release_group_id, artist_id)`.
2. **Composers CRUD & FTS Search (`crates/core/src/storage/composers.rs` *(new)*, `crates/core/src/app/composers.rs` *(new)*):**
   - `ComposerSummary { #[serde(flatten)] pub composer: Composer, pub album_count: usize }`.
   - `ComposerDetails { #[serde(flatten)] pub composer: Composer, pub albums: Vec<AlbumSummary> }`.
   - `App::list_composers()`, `composer(id)`, `create_composer(ComposerInput)`, `update_composer(id, ComposerPatch)`, `delete_composer(id)` (soft-deletes composer and its `release_group_composers` links), `set_album_composers(release_group_id, composer_ids)`.
   - Include `pub composers: Vec<Composer>` in `SearchResults` (`LibraryService::search`).
3. **Catalog metadata enrichment & oldest-first edition listing (`crates/core/src/catalog/`):**
   - Add `first_release_year: Option<i32>` to `CatalogReleaseGroup` and `country: Option<String>` to `CatalogRelease` & `CatalogReleaseSummary`.
   - Populate `first_release_year` from MusicBrainz `first-release-date` (or earliest `release_date` across providers) and `country` in `save_catalog_release`.
   - Add `CatalogProvider::list_group_releases(&self, release_group_mbid: &str)` (implemented for MusicBrainz via rate-limited `GET /ws/2/release?release-group={mbid}&limit=50&fmt=json`, returning candidates with `release_date`, `country`, `track_count`, `format`, `label`; default empty for providers without release-group lookup).
4. **Virtual / subset edition preview & creation (`crates/core/src/app/editions.rs` *(new)*):**
   - `App::edition_candidates(release_id) -> Result<EditionCandidatesReport>`: if the album has a `release_group.mbid`, queries MusicBrainz `list_group_releases`, else searches configured providers by album title + artist; sorts results **oldest-first** (unknown dates last) and collects partial provider errors cleanly.
   - `App::preview_virtual_edition(source_release_id, provider, external_id) -> Result<VirtualEditionPreview>`:
     - Looks up the catalog release (`lookup_release`).
     - Auto-matches each catalog track against the source release's tracks/recordings (1: exact `recording.mbid`, 2: exact normalized title preferring closest duration, 3: fuzzy normalized title match).
     - Returns `catalog_release`, `source_tracks` (for manual override dropdowns), and `matches: Vec<TrackMatchSuggestion>` (`exact` / `likely` / `unmatched`).
   - `App::create_virtual_edition(CreateVirtualEditionRequest) -> Result<ReleaseDetails>`:
     - Creates the new `Release` with `derived_from_release_id = Some(source_release_id)` and its `Track`s pointing to the chosen existing `Recording`s (reusing existing `AudioAsset`s — zero duplicate files!; if a track has `recording_id: None`, creates a new unlinked `Recording`).
     - If `set_as_default` is true, updates `release_group.default_release_id = Some(new_release.id)` in the same transaction.

### Non-Goals
- CLI, HTTP, Desktop, FFI, or UI wiring (Tasks 003–006).

## Acceptance Criteria & Edge Cases
- Offline unit & integration tests cover:
  - `effective_release_id` rules (1 release → sole ID; >1 with default → default ID; >1 without default → `None`; deleting the default release falls back cleanly).
  - `artist_discography` grouping (studio, live, EPs/singles, compilations/soundtracks, appears-on) and chronological `effective_year` ordering.
  - Composer CRUD, FTS5 search, `set_album_composers` (add + remove), and deleting a composer cleans up links.
  - `edition_candidates` oldest-first sorting (offline mock MusicBrainz + fallback search).
  - `preview_virtual_edition` matching studio tracks from a deluxe/50th-anniversary source release (preferring studio duration over live/alternate takes) and `create_virtual_edition` reusing recordings with **zero new `AudioAsset` rows** + setting `derived_from_release_id` and `default_release_id`.

## Verification Commands
```bash
cargo fmt --all --check
cargo clippy -p dsot-core --all-targets -- -D warnings
cargo test -p dsot-core
```
