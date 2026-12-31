# Task 006: Web & Desktop Artist Aggregator UI (Merge & Catalog Enrich) + Docs

- **Index:** [work/tasks/m14/index.md](./index.md)
- **Parent Plan:** [Plan 014](../../plans/014-milestone-14-artist-aggregator-library-polish.md)
- **Depends On:** [Task 004](./004-cli-http-desktop-and-ffi-m14.md), [Task 005](./005-web-desktop-ui-fixes-grid-and-activity.md)

## Scope

### In Scope
1. **Client API wiring (`apps/web/src/lib/client/`):**
   - Add `duplicateArtistGroups()`, `mergeArtists(request)`, `searchCatalogArtists(query, provider?, limit?)`, `lookupCatalogArtist(provider, externalId)`, and `enrichArtist(artistId, request)` to `DsotClient`, `http.ts`, `tauri.ts`, `types.ts`, and `apps/web/tests/fakes.ts`.
2. **Artist Aggregator UI ([#4](https://github.com/Davidblkx/dsot/issues/4)):**
   - Add an entry point from `LibraryView.svelte` (**"Merge & enrich"** button → route `/artists/aggregate` in `App.svelte` / `router.svelte.ts`) and an **"Enrich from catalog"** button on `ArtistDetailView.svelte`.
   - **Duplicates & Merge workflow (`apps/web/src/routes/ArtistAggregatorView.svelte` + focused components):**
     - **Suggested duplicates:** Loads `duplicateArtistGroups()`, displaying each candidate group (e.g. `AC/DC (4 releases)` + `ACDC (1 release)`) with a **"Review & merge"** button that pre-fills the merge selector.
     - **Manual selection:** Search/filter and multi-select any 2+ artists from the library.
     - **Merge preview & confirm:** Pick the surviving primary artist (radio buttons), preview resulting aliases that will be added and total releases that will be combined, remind the user that audio files on disk are not modified, and execute `mergeArtists(...)` with clear result feedback.
   - **Catalog Enrichment workflow (`apps/web/src/components/ArtistEnrichModal.svelte` or panel reusable from both Aggregator and Artist Detail):**
     - Search configured catalogs (`searchCatalogArtists`) for the artist name (editable query + optional provider filter).
     - Pick a search hit → `lookupCatalogArtist(provider, external_id)` → display a field-by-field preview comparing current values vs. fetched values (`name`, `sort_name`, `disambiguation`, `mbid`, `aliases`, external ID):
       - **Empty fields are checked by default.**
       - **Already-populated fields are unchecked by default** (user can tick to overwrite).
     - Click **Apply** → calls `enrichArtist(...)` and refreshes the artist view.
3. **Vitest tests:**
   - Add tests in `apps/web/tests/` covering duplicate suggestion merge, manual multi-artist merge, and catalog enrichment preview (empty pre-checked vs. existing unchecked) + apply.
4. **Documentation (`docs/`):**
   - Update `docs/guide/` (library management: card view, artist merge & catalog enrichment, activity/tasks drawer), `docs/reference/cli.md` (`dsot artist duplicates|merge|enrich`), and `docs/reference/http-api.md` (all new `/api/v1/artists/*`, `/api/v1/catalog/artists/*`, `/api/v1/tasks*` endpoints).

### Non-Goals
- Android UI changes (Task 007).
- Automatic file reorganization on merge.

## Acceptance Criteria & Edge Cases
- Selecting fewer than 2 artists disables the Merge action; primary artist must be one of the selected artists.
- Catalog enrichment handles partial provider errors gracefully (shows results from working providers + warning for failed providers).
- All relative Markdown links under `docs/` resolve cleanly.
- `svelte-check`, `prettier --check`, `vitest run`, and `vite build` all pass with zero warnings.

## Verification Commands
```bash
npm --prefix apps/web run check
npm --prefix apps/web run test
npm --prefix apps/web run build
```
