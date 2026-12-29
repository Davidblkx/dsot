# Task 001: Synced `external_ids` Table (`005_external_ids.sql`) & Provider-Aware Catalog Persistence

- **Milestone Index:** [m4/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 004: Milestone 4 — Multi-Provider Catalog](../../plans/004-milestone-4-multi-provider-catalog.md) (Phase 1)
- **ADRs:** [ADR 001](../../../docs/adr/001-sync-and-schema-evolution.md), [ADR 006](../../../docs/adr/006-multi-provider-catalog-and-external-ids.md)
- **Depends On:** None

## Goal

Add the generic synced `external_ids` table (`005_external_ids.sql`, keeping `schema_epoch = 1`) and update `Catalog*` DTOs and `save_catalog_release` so entities imported from any provider (MusicBrainz, Deezer, Discogs, or future providers) persist their provider-scoped IDs and deduplicate idempotently across re-imports.

## Scope

### Files / Modules to Create or Modify
- `crates/core/src/model/external_id.rs` — `EntityKind` (lossless enum: `Artist`, `ReleaseGroup`, `Release`, `Recording`, `Track`, `Custom(String)`) and `ExternalId` (`id`, `entity_kind`, `entity_id`, `provider`, `external_id`, `deleted`).
- `crates/core/src/model/mod.rs` — re-export `EntityKind`, `ExternalId`.
- `crates/core/src/storage/sql/005_external_ids.sql` — additive migration creating `external_ids` + indexes `idx_external_ids_lookup (entity_kind, provider, external_id)` and `idx_external_ids_entity (entity_kind, entity_id)`.
- `crates/core/src/storage/migrations.rs` — append `include_str!("sql/005_external_ids.sql")` (keep `SCHEMA_EPOCH = 1`!).
- `crates/core/src/storage/entities/` — add `LibraryEntity` impl for `ExternalId` and register in `entities::projectors()`.
- `crates/core/src/storage/external_ids.rs` (or `library.rs` / focused submodule) — `LibraryService` helpers: `find_by_external_id<E>(provider, external_id)`, `register_external_id(entity_kind, entity_id, provider, external_id)` (idempotent), `external_ids_of(entity_kind, entity_id)`.
- `crates/core/src/catalog/mod.rs` & `crates/core/src/catalog/persist.rs` — add optional `external_id: Option<String>` on `CatalogArtist`, `CatalogReleaseGroup`, `CatalogRecording`, `CatalogTrack` (alongside existing `CatalogRelease.external_id` and `mbid`s), and update `save_catalog_release(library, provider, &CatalogRelease)` to look up existing entities by `mbid` **or** `(entity_kind, provider, external_id)` and register all non-empty external IDs!
- `crates/core/src/catalog/musicbrainz.rs` & existing call sites — populate `external_id` where applicable and pass `provider.name()` into `save_catalog_release`.
- `crates/core/tests/sync_integration.rs` — add mixed-version sync test proving M1–M3 stores relay `external_ids` cleanly with identical `root_hash`.

### Explicit Non-Goals
- Do **not** remove existing `mbid` columns or bump `SCHEMA_EPOCH`.
- Do **not** implement Deezer, Discogs, or `[catalog]` config yet (Tasks 002–004).

## Design Requirements

1. **Idempotent External ID Registration:**
   - `register_external_id` normalizes `provider` to lowercase ASCII and trims `external_id`; if a non-deleted row for `(entity_kind, entity_id, provider, external_id)` already exists, it is a no-op (no duplicate cells!).
2. **Lookup & Deduplication in `save_catalog_release`:**
   - Lookup priority for each entity (`Artist`, `ReleaseGroup`, `Release`, `Recording`, `Track`):
     1. Existing `mbid` match (when `mbid` is `Some`)
     2. Existing `external_ids` match for `(entity_kind, provider, external_id)` (when `external_id` is `Some`)
     3. Create a new entity with `EntityId::new()`
   - After saving the entity, call `register_external_id` for its `(provider, external_id)` (if non-empty).

## Acceptance Criteria & Edge Cases

- [ ] CRUD + soft-delete works for `ExternalId` via `LibraryService`.
- [ ] Re-importing the exact same non-MBID `CatalogRelease` (e.g., `provider = "deezer"`, `external_id = "302127"`, `mbid = None`) twice preserves every `EntityId` and creates zero duplicate artists, release groups, releases, recordings, tracks, or `external_ids` rows.
- [ ] One `Release` can hold multiple `ExternalId` rows (e.g., both `"musicbrainz"` and `"discogs"`).
- [ ] Mixed-version sync test proves `external_ids` relays intact through an older-projector store.

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```
