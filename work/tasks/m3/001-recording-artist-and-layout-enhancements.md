# Task 001: Albumless Recording Artist Link (`004_recording_artist.sql`) & Richer `layout` Placeholders

- **Milestone Index:** [m3/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 003: Milestone 3 — Local File Management](../../plans/003-milestone-3-local-file-management.md) (Phases 1–2)
- **ADRs:** [ADR 001](../../../docs/adr/001-sync-and-schema-evolution.md), [ADR 005](../../../docs/adr/005-local-file-import-organization-and-tagging.md)
- **Depends On:** None

## Goal

Fix Milestone 2's albumless-file limitation by adding an optional `artist_id` column on `recordings` (additive migration `004_recording_artist.sql`, keeping `schema_epoch = 1`), updating `assets_of_artist` and the offline scanner matcher, and extending `layout` templates with `{year}`, `{album_artist}`, and smart `{disc_prefix}`.

## Scope

### Files / Modules to Create or Modify
- `crates/core/src/model/recording.rs` — add `pub artist_id: Option<EntityId>` (default `None`) to `Recording`.
- `crates/core/src/storage/sql/004_recording_artist.sql` — additive migration adding `artist_id BLOB` + index `idx_recordings_artist_id` on `recordings`.
- `crates/core/src/storage/migrations.rs` — append `include_str!("sql/004_recording_artist.sql")` to `MIGRATIONS` (keep `SCHEMA_EPOCH = 1`!).
- `crates/core/src/storage/entities/catalog.rs` — add `ColumnSpec::optional("artist_id", ColumnKind::Id)` to `Recording::COLUMNS`, `to_values()`, and `from_row()`.
- `crates/core/src/storage/files.rs` — update `LibraryService::assets_of_artist(artist_id)` to return assets whose recording is linked **either** via `tracks → releases → release_groups.artist_id` **or** directly via `recordings.artist_id` (deduplicated).
- `crates/core/src/files/matcher.rs` — when scanning/linking a file with an artist tag and no album tag, set `recording.artist_id = Some(artist.id)`.
- `crates/core/src/files/layout.rs` — add `{year}`, `{album_artist}`, and `{disc_prefix}` placeholders to `LayoutMetadata` and `render_layout`, keeping all existing placeholders (`{artist}`, `{album}`, `{disc}`, `{track}`, `{track:02}`, `{title}`, `{ext}`) backward compatible.
- `crates/core/src/files/volume.rs` (or wherever `LayoutMetadata` is populated from `LibraryService`) — populate `year` (first 4 digits of `release.release_date`), `album_artist`, and `disc_count` (`max(disc_number)` for that release).
- `crates/core/tests/sync_integration.rs` — add additive sync test confirming older M1/M2 stores relay `recordings.artist_id` cleanly.

### Explicit Non-Goals
- Do **not** bump `SCHEMA_EPOCH`.
- Do **not** implement `organize_volume`, tag writing, or `CatalogProvider` yet (Tasks 002–004).

## Design Requirements

1. **`Recording::artist_id`:**
   - Optional (`Option<EntityId>`), synced as `CellValue::Blob(16 bytes)` / `Null`.
   - `LibraryService::assets_of_artist(artist_id)` must still verify the artist exists (consistent with M2) and return union of album-linked and directly-linked recording assets without duplicates.
2. **New `layout` Placeholders:**
   - `{year}`: 4-digit year prefix from `release.release_date` (e.g., `"1977-01-23"` → `"1977"`), fallback `"0000"`.
   - `{album_artist}`: release group's artist name, fallback to recording's artist name, fallback `"Unknown Artist"`.
   - `{disc_prefix}`: `format!("{disc}-")` when `disc_count > 1`, else `""` (empty string—so single-disc albums render `01 - Title.flac` and multi-disc albums render `2-01 - Title.flac`).
   - Validate all new placeholders in `validate_layout` (reject unknown `{foo}` placeholders as before).

## Acceptance Criteria & Edge Cases

- [ ] Scanning a tagged audio file with `artist` + `title` and **no** `album` sets `recording.artist_id = Some(artist.id)`, and `LibraryService::assets_of_artist(artist.id)` (plus `sync-to --artist`) finds it.
- [ ] `{year}`, `{album_artist}`, and `{disc_prefix}` render cleanly for single-disc (`disc_count = 1`) and multi-disc (`disc_count = 2`) releases, and sanitize special characters.
- [ ] Existing default layout `"{artist}/{album}/{disc}-{track:02} - {title}.{ext}"` continues to render identically.
- [ ] Additive sync test verifies `recordings.artist_id` syncs and relays through an older-projector store with identical `root_hash`.

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```
