# Task 004: CLI, HTTP API, Desktop (Tauri) & UniFFI Wiring for M14

- **Index:** [work/tasks/m14/index.md](./index.md)
- **Parent Plan:** [Plan 014](../../plans/014-milestone-14-artist-aggregator-library-polish.md)
- **Depends On:** [Task 001](./001-acl-safe-writes-and-artist-aggregator-core.md), [Task 002](./002-catalog-artist-search-and-enrichment.md), [Task 003](./003-core-task-progress-and-cancellation.md)

## Scope

### In Scope
1. **CLI (`apps/cli/src/commands/`):**
   - `dsot artist duplicates` — lists suggested duplicate groups with release counts (supports `--json`).
   - `dsot artist merge <TARGET_ID> <SOURCE_ID>...` — merges duplicate artists into `<TARGET_ID>`, prints summary (supports `--json`).
   - `dsot artist enrich <ARTIST_ID> [--provider <NAME>] [--from <PROVIDER:EXTERNAL_ID>] [--overwrite] [--dry-run]` — looks up artist metadata from configured catalogs (or a specific `provider:external_id`), previews changes when `--dry-run`, fills empty fields by default (or overwrites existing fields with `--overwrite`), supports `--json`.
2. **HTTP API (`apps/cli/src/http/`):**
   - All new routes behind `require_login` (add to auth test coverage in `apps/cli/src/http/tests/auth.rs`):
     - `GET /api/v1/artists` — returns `Vec<ArtistSummary>` (flattened `Artist` + `release_count`, backward-compatible with existing clients).
     - `GET /api/v1/artists/duplicates` → `Vec<DuplicateArtistGroup>`
     - `POST /api/v1/artists/merge` (`MergeArtistsRequest`) → `MergeArtistsReport`
     - `POST /api/v1/artists/{id}/enrich` (`EnrichArtistRequest` body without needing redundant `artist_id`) → `EnrichArtistReport`
     - `GET /api/v1/catalog/artists/search?q=...&provider=...&limit=...` → `CatalogArtistSearchReport`
     - `GET /api/v1/catalog/artists/{provider}/{external_id}` → `CatalogArtistDetails`
     - `GET /api/v1/tasks` → `Vec<TaskInfo>`
     - `POST /api/v1/tasks/{id}/cancel` → `{ "cancelled": bool }`
     - `POST /api/v1/tasks/clear` → `{ "cleared": usize }`
3. **Desktop Tauri Commands (`apps/desktop/src-tauri/src/`):**
   - Update `list_artists` to return `Vec<ArtistSummary>` (flattened `Artist` + `release_count`).
   - Add and register in `lib.rs` invoke handler:
     - `duplicate_artist_groups`, `merge_artists`, `enrich_artist`
     - `search_catalog_artists`, `lookup_catalog_artist`
     - `list_tasks`, `cancel_task`, `clear_finished_tasks`
4. **UniFFI Bindings (`crates/ffi/src/`):**
   - Add `release_count: u32` to FFI artist summary/list (or `FfiArtistSummary` / `Artist` field — keep Kotlin call sites clean).
   - Expose FFI records & `DsotApp` methods for:
     - `duplicate_artist_groups`, `merge_artists`, `enrich_artist`
     - `search_catalog_artists`, `lookup_catalog_artist`
     - `tasks`, `cancel_task`, `clear_finished_tasks`

### Non-Goals
- Web/Desktop Svelte UI changes (Tasks 005 & 006).
- Android Kotlin UI changes (Task 007).

## Acceptance Criteria & Edge Cases
- CLI integration tests cover `dsot artist duplicates`, `dsot artist merge` (including invalid self-merge error), and `dsot artist enrich --dry-run`.
- HTTP API tests verify auth protection on every new endpoint, `release_count` on `GET /api/v1/artists`, duplicate/merge/enrich round-trip, and `/api/v1/tasks*`.
- Desktop command tests (`apps/desktop/src-tauri/tests/commands.rs`) and `crates/ffi/tests/ffi_facade.rs` cover all new commands/methods offline.
- Code hygiene limits pass across `apps/cli`, `crates/ffi`, and `apps/desktop/src-tauri`.

## Verification Commands
```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo clippy --locked --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
```
