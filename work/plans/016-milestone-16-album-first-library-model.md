# Plan 016: Milestone 16 — Album-First Library Model, Virtual Editions, Discography Sections & Composers

- **Status:** Approved
- **Tasks:** [work/tasks/m16/index.md](../tasks/m16/index.md)
- **ADRs:**
  - [ADR 009: Album-First Library Model, Virtual Editions, and Composers](../../docs/adr/009-album-first-library-model.md)
  - [ADR 001: Sync and Schema Evolution](../../docs/adr/001-sync-and-schema-evolution.md)
- **References:**
  - [README.md](../../README.md)

## Goal

Refine DSOT's library model and UIs around an **album-first collector's workflow** before building queues and playlists:

1. **Additive CRDT-Safe Schema (`006_album_model.sql`, `schema_epoch = 1`):**
   - `release_groups`: add `first_release_year INTEGER` and `default_release_id BLOB`.
   - `releases`: add `derived_from_release_id BLOB` and `country TEXT`.
   - `ReleaseGroupType`: add `Compilation` and `Soundtrack`.
   - New synced tables: `composers` (+ `composers_fts`), `release_group_composers`, and `release_group_contributors`.
2. **Album-First Navigation & Default Editions:**
   - UI terminology: `ReleaseGroup` → **Album**, `Release` → **Album Release / Edition**.
   - Single-release albums and multi-release albums with a `default_release_id` open directly to that release (with an **"Editions (N)"** switcher to view/switch/set default). Multi-release albums with no default open an edition picker.
   - Populate `first_release_year` automatically on catalog import (MusicBrainz `first-release-date` or earliest release date) and allow manual editing.
3. **Virtual / Subset Editions ("Create Edition from Catalog"):**
   - From any Release, search catalog releases for that album (by `release_group.mbid` on MusicBrainz when available, or by album + artist across configured providers), **sorted oldest-first** with year, country, track count, format, and label.
   - Auto-match the chosen catalog release's tracks to the source release's existing `Recording`s (by recording MBID, normalized title, and duration), let the user review and manually adjust any track mapping in a preview UI, and create the virtual `Release` (`derived_from_release_id = Some(source_id)`) reusing the existing recordings/files (**zero duplicate files**) with an optional **"Set as default edition"** toggle.
4. **Discography Sections & "Appears On":**
   - Artist pages cleanly separate **Albums** (studio, sorted by `first_release_year`), **Live Albums**, **EPs & Singles**, **Compilations & Soundtracks**, and **Appears On** (hiding empty sections).
   - Allow adding/removing explicit album contributors (`release_group_contributors`) and also surface implicit recording-level collaborations (`recordings.artist_id != release_group.artist_id`).
5. **Classical Composers & Library Mode Switcher (`Artists | Albums | Composers`):**
   - Full CRUD for `Composer` + linking/unlinking composers on any Album (`ReleaseGroup`).
   - Include composers in full-text `search`.
   - Library screen across **Web, Desktop, and Android** offers **Artists | Albums | Composers** (all supporting List & Card Grid views; Albums sortable by **Year**, **Title**, or **Recently Added**; Composer detail lists all composed albums with performer & year).

### Explicit Non-Goals

- Automatic classical composer scraping from MusicBrainz work relations (manual assignment for M16; catalog composer auto-import can be added later).
- Playback queues, playlists, or progressive streaming (next milestones once the library model is settled).
- Multi-artist primary credit strings (e.g. structured artist-credit join phrases like `"feat."`).

---

## Phase 1: Schema Migration, Models, CRDT Sync & Core Services (`crates/core`)

**Modules:**
- `crates/core/src/storage/sql/006_album_model.sql` *(new)* + `crates/core/src/storage/migrations.rs` + `projector.rs`
- `crates/core/src/model/{release_group,release,composer,mod}.rs`
- `crates/core/src/storage/{composers,albums,library,entities/}.rs`
- `crates/core/src/app/{library,library_types,composers,albums}.rs`

### 1.1 Additive Migration `006_album_model.sql`
- `ALTER TABLE release_groups ADD COLUMN first_release_year INTEGER;`
- `ALTER TABLE release_groups ADD COLUMN default_release_id BLOB;`
- `ALTER TABLE releases ADD COLUMN derived_from_release_id BLOB;`
- `ALTER TABLE releases ADD COLUMN country TEXT;`
- `CREATE TABLE composers (...) STRICT;` + `composers_fts` + insert/update/delete triggers.
- `CREATE TABLE release_group_composers (seq, id, release_group_id, composer_id, deleted) STRICT;` + indexes.
- `CREATE TABLE release_group_contributors (seq, id, release_group_id, artist_id, deleted) STRICT;` + indexes.
- Register all new entities and columns in `EntityKind`, `LibraryEntity`, `sync/projector.rs`, and `sync_integration.rs` (proving older-epoch/reproject & 2-node CRDT sync round-trips!).

### 1.2 Album Summaries, Default Release & Discography Grouping
- `AlbumSummary`: `release_group: ReleaseGroup`, `artist_name: String`, `release_count: usize`, `effective_release_id: Option<EntityId>` (returns `default_release_id` if valid & non-deleted, else the sole release ID if `release_count == 1`, else `None`), `effective_year: Option<i32>` (`first_release_year` or earliest release year), `composers: Vec<Composer>`.
- `App::list_albums()` (single SQL query with artist name, release count, effective default release, earliest year).
- `App::artist_discography(artist_id)` (or enriched `ArtistDetails`): returns albums grouped cleanly into `albums` (studio), `live_albums`, `eps_and_singles`, `compilations_and_soundtracks`, and `appears_on` (union of `release_group_contributors` and albums containing a track whose `recording.artist_id == artist_id` while `release_group.artist_id != artist_id`), sorted chronologically by `effective_year` then title.
- `App::set_default_release(release_group_id, release_id: Option<EntityId>)` (validates release belongs to that group).
- `App::update_release_group(id, ReleaseGroupPatch)` (title, `primary_type`, `first_release_year`, `default_release_id`).
- `App::add_album_contributor` / `remove_album_contributor`.
- `App::list_composers` (with `album_count`), `composer(id)` (with `albums: Vec<AlbumSummary>`), `create_composer`, `update_composer`, `delete_composer`, `set_album_composers(release_group_id, composer_ids)`.
- Update `LibraryService::search` to include `composers: Vec<Composer>`.
- Update `merge_artists` (from M14) to also migrate `release_group_contributors` when merging duplicate artists!

---

## Phase 2: Catalog Release-Group Lookup & Virtual Edition Builder (`crates/core`)

**Modules:**
- `crates/core/src/catalog/{mod,musicbrainz,deezer,discogs,chain,persist}.rs`
- `crates/core/src/app/editions.rs` *(new)*

### 2.1 Catalog Metadata Enrichment
- Capture `first_release_year` (parsed from MusicBrainz `first-release-date` or earliest `release_date`) and `country` (`Option<String>`) in `CatalogReleaseGroup` / `CatalogRelease` / `CatalogReleaseSummary`, and persist them in `save_catalog_release`.
- Add `CatalogProvider::list_group_releases(release_group_mbid: &str)` on MusicBrainz (`GET /ws/2/release?release-group={mbid}&limit=50&fmt=json`), returning `Vec<CatalogReleaseSummary>` with `release_date`, `country`, `track_count`, `format`, `label`, sorted **oldest-first** (unknown dates last).
- Fallback when no `release_group.mbid` is known: search configured providers by album title + artist and sort oldest-first.

### 2.2 Virtual Edition Preview & Creation
- `App::edition_candidates(release_id) -> Result<EditionCandidatesReport>` (lists catalog releases for this release's album, sorted oldest-first, with partial provider errors).
- `App::preview_virtual_edition(source_release_id, provider, external_id) -> Result<VirtualEditionPreview>`:
  - Fetches the catalog release's full tracklist (`lookup_release`).
  - Matches each catalog track against the source release's existing tracks/recordings:
    1. Exact `recording.mbid` match
    2. Exact normalized title match (preferring closest duration when multiple takes exist, e.g. studio vs. live/alternate!)
    3. Fuzzy normalized title prefix/similarity match
  - Returns `VirtualEditionPreview { catalog_release, source_tracks, matches: Vec<TrackMatchSuggestion> }` where each suggestion has `catalog_track`, `suggested_recording_id: Option<EntityId>`, `confidence` (`exact`, `likely`, `unmatched`).
- `App::create_virtual_edition(CreateVirtualEditionRequest) -> Result<ReleaseDetails>`:
  - Accepts `source_release_id`, `title`, `release_date`, `country`, `format`, `label`, `mbid`, `external_id`, `tracks: Vec<VirtualTrackInput>` (each with `disc_number`, `position`, `title`, `recording_id: Option<EntityId>`), and `set_as_default: bool`.
  - Validates all referenced `recording_id`s exist (if a track has `recording_id: None`, creates a new unlinked `Recording` so the tracklist is still complete; mapped tracks reuse the exact existing `Recording`s and audio files!).
  - Creates the `Release` with `derived_from_release_id = Some(source_release_id)`, saves all `Track`s in one transaction, and optionally updates `release_group.default_release_id`.

---

## Phase 3: CLI, HTTP API, Desktop (Tauri) & UniFFI

**Modules:**
- `apps/cli/src/commands/` (`album.rs` / `composer.rs` / `release.rs`), `apps/cli/src/http/` (`library.rs`, `composers.rs`, `editions.rs`, `tests/`)
- `apps/desktop/src-tauri/src/commands/` (`library.rs`, `composers.rs`, `editions.rs`, `lib.rs`)
- `crates/ffi/src/` (`library.rs`, `composers.rs`, `editions.rs`, `records.rs`, `lib.rs`)

- **CLI:**
  - `dsot composer list|add|show|delete` and `dsot album set-composers|set-default|set-year` (plus `dsot release create-edition <SOURCE_RELEASE_ID> --from <PROVIDER:ID> [--set-default]`).
- **HTTP API** (all behind `require_login`):
  - `GET /api/v1/albums` (`Vec<AlbumSummary>`)
  - `PATCH /api/v1/release-groups/{id}` (`ReleaseGroupPatch`: title, `primary_type`, `first_release_year`, `default_release_id`)
  - `PUT /api/v1/release-groups/{id}/composers` (`{ composer_ids }`)
  - `POST /api/v1/release-groups/{id}/contributors` & `DELETE /api/v1/release-groups/{id}/contributors/{artist_id}`
  - `GET /api/v1/composers`, `POST /api/v1/composers`, `GET /api/v1/composers/{id}`, `PATCH /api/v1/composers/{id}`, `DELETE /api/v1/composers/{id}`
  - `GET /api/v1/releases/{id}/edition-candidates`
  - `POST /api/v1/releases/{id}/virtual-edition/preview`
  - `POST /api/v1/releases/{id}/virtual-edition`
- **Desktop (Tauri) & UniFFI (`crates/ffi`):** Full command/binding parity + offline tests (`the_interface_and_the_app_have_the_same_commands` green).

---

## Phase 4: Web & Desktop UI (`apps/web`)

**Modules:** `apps/web/src/routes/`, `apps/web/src/components/`, `apps/web/src/lib/client/`, `apps/web/tests/`

- **UI terminology pass:** Rename user-facing "Release group" → **Album** and "Release" → **Album release / Edition** consistently.
- **Library switcher (`LibraryView.svelte`):**
  - Top segmented control / tabs: **Artists | Albums | Composers** (persisted in `localStorage`, all supporting List & Card Grid + filter).
  - **Albums view:** sortable by **Year**, **Title**, or **Recently added**; clicking an album jumps straight to its `effective_release_id` (or opens the edition picker if multiple releases exist with no default!).
  - **Composers view:** list/grid with album count + **"Add composer"** button → `/composers/{id}` (`ComposerDetailView.svelte`) showing all albums composed by them (with performer name, year, and click-through to the album's default release).
- **Artist Detail (`ArtistDetailView.svelte`):**
  - Grouped sections (hiding empty ones): **Albums** (by year), **Live Albums**, **EPs & Singles**, **Compilations & Soundtracks**, **Appears On**.
  - Album cards show original year, release count badge (only when >1), and open the default release directly.
- **Release / Album View (`ReleaseView.svelte` + `VirtualEditionModal.svelte`):**
  - If the Album has >1 release, show an **"Editions (N)"** bar/dropdown at the top with a **"Set as default"** toggle and virtual-edition badge (*"Virtual edition · uses files from …"*).
  - Editable **Album** metadata (Year, Type, Composers picker, Contributors picker).
  - **"Create edition from catalog"** button → modal listing oldest-first candidates (year, country, track count, format, label) → track-by-track mapping preview with dropdowns to manually override any track → **"Set as default edition"** checkbox → Create!
- Vitest tests covering Library switcher, Artist discography sections, Default edition switching, Composer CRUD/linking, and Virtual Edition preview/creation.

---

## Phase 5: Android UI & Docs (`apps/android`, `docs/`)

**Modules:** `apps/android/app/src/main/java/pt/davidpires/dsot/`, `apps/android/app/src/test/`, `docs/`

- **Library switcher (`LibraryScreen.kt`):** **Artists | Albums | Composers** tabs (all supporting List & adaptive Card Grid), Album sorting (Year / Title / Recent), and Composer detail pane (`ComposerPane.kt`).
- **Artist Detail (`ArtistPane.kt`):** Grouped discography sections (**Albums**, **Live Albums**, **EPs & Singles**, **Compilations & Soundtracks**, **Appears On**), direct open to default edition, and **Editions (N)** switcher + Set as default + Virtual edition badge + Album metadata (year/type/composers) + **"Create edition from catalog"** dialog with track-mapping overrides.
- Update Android Auto (`DsotMediaTree.kt`) to prefer an album's `effective_release_id` (default release) when listing an artist's albums!
- Android unit tests + `:app:lintDebug`.
- **Docs:** Link `docs/adr/009-album-first-library-model.md` in `docs/adr/README.md`, update user guides (`docs/guide/`), `docs/reference/cli.md`, and `docs/reference/http-api.md`.

---

## Verification Matrix

1. **Core & Sync Tests:** `cargo test --workspace` proves migration `006_album_model.sql` upgrades cleanly, `schema_epoch = 1` CRDT sync converges `first_release_year`, `default_release_id`, `derived_from_release_id`, `composers`, `release_group_composers`, and `release_group_contributors` across 2 nodes; artist discography grouping + "Appears On"; virtual edition track matching & creation reusing recordings with zero duplicate assets; artist merge migrates contributors.
2. **CLI, HTTP API, Desktop & FFI:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, headless `dsot-cli --no-default-features`, `cargo test --workspace`, `cargo clippy/test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml`.
3. **Web & Android:** `npm --prefix apps/web run check && test && build`, `cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug`.
4. **Docs:** Zero broken relative Markdown links across `docs/`.

---

## Proposed Task Breakdown (`work/tasks/m16/` — After Plan Approval)

1. `001-schema-models-and-crdt-sync.md` — Migration `006_album_model.sql`, `Composer`, `ReleaseGroupComposer`, `ReleaseGroupContributor`, `ReleaseGroupType::{Compilation,Soundtrack}`, `first_release_year`, `default_release_id`, `derived_from_release_id`, `country`, CRDT projector/sync tests, and `merge_artists` contributor migration.
2. `002-album-discography-composers-and-virtual-editions-core.md` — `AlbumSummary`, `artist_discography` (studio/live/EPs/compilations/appears-on), Composer CRUD + FTS search, MusicBrainz `list_group_releases` (oldest-first), and `edition_candidates` / `preview_virtual_edition` / `create_virtual_edition` with offline mock tests.
3. `003-cli-http-desktop-and-ffi-m16.md` — CLI commands, HTTP `/api/v1/albums`, `/api/v1/composers*`, `/api/v1/release-groups/*`, `/api/v1/releases/{id}/virtual-edition*` (all behind `require_login`), Desktop Tauri commands, and UniFFI bindings + tests.
4. `004-web-desktop-library-switcher-discography-and-composers.md` — UI terminology pass (Album / Album release), Library `Artists | Albums | Composers` switcher, Artist discography sections, default edition routing + Editions switcher, and Composer detail + Album composer/contributor editing.
5. `005-web-desktop-virtual-edition-ui-and-docs.md` — "Create edition from catalog" modal (oldest-first candidates + manual track-mapping preview + set default) + Vitest tests + `docs/` updates.
6. `006-android-album-model-composers-and-virtual-editions.md` — Android Library `Artists | Albums | Composers` switcher, Artist discography sections, Editions switcher + default edition + Android Auto default-release preference, Composers UI, Virtual Edition dialog, and Android unit tests + lint.
