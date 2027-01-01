# Task 001: Additive Schema (`006_album_model.sql`), Domain Models & CRDT Sync (`crates/core`)

- **Index:** [work/tasks/m16/index.md](./index.md)
- **Parent Plan:** [Plan 016](../../plans/016-milestone-16-album-first-library-model.md)
- **ADR:** [ADR 009: Album-First Library Model, Virtual Editions, and Composers](../../../docs/adr/009-album-first-library-model.md)
- **Depends On:** None

## Scope

### In Scope
1. **Additive SQLite migration (`crates/core/src/storage/sql/006_album_model.sql` *(new)* + `migrations.rs`):**
   - Keep `schema_epoch = 1`!
   - `ALTER TABLE release_groups ADD COLUMN first_release_year INTEGER;`
   - `ALTER TABLE release_groups ADD COLUMN default_release_id BLOB;`
   - `ALTER TABLE releases ADD COLUMN derived_from_release_id BLOB;`
   - `ALTER TABLE releases ADD COLUMN country TEXT;`
   - `CREATE TABLE composers (seq INTEGER PRIMARY KEY, id BLOB NOT NULL UNIQUE, mbid TEXT, name TEXT NOT NULL, sort_name TEXT, disambiguation TEXT, deleted INTEGER NOT NULL DEFAULT 0) STRICT;` + `idx_composers_mbid` + `composers_fts` virtual table & insert/update/delete triggers (matching `artists_fts`).
   - `CREATE TABLE release_group_composers (seq INTEGER PRIMARY KEY, id BLOB NOT NULL UNIQUE, release_group_id BLOB NOT NULL, composer_id BLOB NOT NULL, deleted INTEGER NOT NULL DEFAULT 0) STRICT;` + indexes on `release_group_id` and `composer_id`.
   - `CREATE TABLE release_group_contributors (seq INTEGER PRIMARY KEY, id BLOB NOT NULL UNIQUE, release_group_id BLOB NOT NULL, artist_id BLOB NOT NULL, deleted INTEGER NOT NULL DEFAULT 0) STRICT;` + indexes on `release_group_id` and `artist_id`.
2. **Domain models (`crates/core/src/model/`):**
   - `ReleaseGroupType`: add `Compilation = "compilation"` and `Soundtrack = "soundtrack"` to `lossless_enum!`.
   - `ReleaseGroup`: add `pub first_release_year: Option<i32>` and `pub default_release_id: Option<EntityId>` (default `None` with `#[serde(default)]`).
   - `Release`: add `pub derived_from_release_id: Option<EntityId>` and `pub country: Option<String>` (default `None` with `#[serde(default)]`).
   - New `crates/core/src/model/composer.rs`: `Composer`, `ReleaseGroupComposer`, `ReleaseGroupContributor`.
   - Extend `EntityKind` with `Composer`, `ReleaseGroupComposer`, `ReleaseGroupContributor`.
3. **CRDT entities, projector & artist merge (`crates/core/src/storage/`):**
   - Implement `LibraryEntity` (and `MbidEntity` for `Composer`) for all new models and update `ReleaseGroup` / `Release` row/cell mappings.
   - Register all new tables/columns in `projector.rs` so `reproject` and incremental cell sync handle them cleanly.
   - Update `crates/core/src/storage/artists/merge.rs` so merging duplicate artists also moves `release_group_contributors` (deduplicating against the target artist and avoiding self-contributor if the target is already `release_group.artist_id`).

### Non-Goals
- Discography grouping, Composer `App` API, or Virtual Edition catalog matching (Task 002).
- CLI, HTTP, Desktop, FFI, or UI wiring (Tasks 003–006).

## Acceptance Criteria & Edge Cases
- Opening an existing DB migrates cleanly from version 5 to 6 without losing data.
- `sync_integration.rs` verifies CRDT sync across 2 stores for `first_release_year`, `default_release_id`, `derived_from_release_id`, `country`, `Composer`, `ReleaseGroupComposer`, and `ReleaseGroupContributor` (including older-version relay & reproject!).
- `merge_artists` migrates `release_group_contributors` cleanly without duplicates.

## Verification Commands
```bash
cargo fmt --all --check
cargo clippy -p dsot-core --all-targets -- -D warnings
cargo test -p dsot-core
```
