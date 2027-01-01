# Task 004: Web & Desktop Library Switcher (`Artists | Albums | Composers`), Discography Sections & Default Editions (`apps/web`)

- **Index:** [work/tasks/m16/index.md](./index.md)
- **Parent Plan:** [Plan 016](../../plans/016-milestone-16-album-first-library-model.md)
- **ADR:** [ADR 009: Album-First Library Model, Virtual Editions, and Composers](../../../docs/adr/009-album-first-library-model.md)
- **Depends On:** [Task 003](./003-cli-http-desktop-and-ffi-m16.md)

## Scope

### In Scope
1. **Client types & methods (`apps/web/src/lib/client/`):**
   - Add all M16 types (`AlbumSummary`, `Composer`, `ComposerSummary`, `ComposerDetails`, `ReleaseGroupPatch`, `EditionCandidatesReport`, `VirtualEditionPreview`, `CreateVirtualEditionRequest`) and wire `http.ts`, `tauri.ts`, `index.ts`, and `tests/fakes.ts` (keeping Desktop `the_interface_and_the_app_have_the_same_commands` green!).
2. **UI Terminology Pass:**
   - Use **Album** (for `ReleaseGroup`) and **Album release** / **Edition** (for `Release`) consistently across Library, Artist, Album/Release, Search, and forms.
3. **Library Mode Switcher (`apps/web/src/routes/LibraryView.svelte`):**
   - Add a top switcher: **Artists | Albums | Composers** (persisted in `localStorage` as `dsot.library.tab`), all supporting List & Card Grid + filter.
   - **Albums tab:** Sortable by **Year**, **Title**, or **Recently added**; each item shows album title, artist name, original year, and type badge (if not Studio Album) + edition count badge (only when `release_count > 1`).
     - Clicking an Album navigates directly to `/releases/{effective_release_id}` when a single or default edition exists, or to `/albums/{release_group_id}` (edition picker) when multiple editions exist with no default set.
   - **Composers tab:** Lists composers with album count + **"Add composer"** button (`ComposerForm.svelte`) → `/composers/{id}` (`ComposerDetailView.svelte`) showing all composed albums (with performer name, original year, and direct link to each album's default edition).
4. **Artist Detail Discography Sections (`apps/web/src/routes/ArtistDetailView.svelte`):**
   - Group albums into distinct sections (hiding empty sections):
     1. **Albums** (studio, sorted by `effective_year`)
     2. **Live Albums**
     3. **EPs & Singles**
     4. **Compilations & Soundtracks**
     5. **Appears On**
   - Clicking any album opens its `effective_release_id` directly (or edition picker if multiple editions & no default).
5. **Album / Release View Enhancements (`apps/web/src/routes/ReleaseView.svelte` + edition picker route `/albums/{id}`):**
   - When an album has >1 edition, render an **"Editions (N)"** switcher bar at the top showing each edition (year, country, format, virtual badge if derived) with a **"Set as default"** button.
   - Show a clear **"Virtual edition"** badge (linking to the source release) when `derived_from_release_id != null`.
   - Allow editing **Album** details (original Year, Type, Composers multi-select/picker, Contributors picker).
   - Update `SearchView.svelte` to display matching **Composers** alongside Artists/Albums/Recordings.

### Non-Goals
- "Create edition from catalog" Virtual Edition modal & `docs/` updates (Task 005).
- Android UI changes (Task 006).

## Acceptance Criteria & Edge Cases
- Vitest tests verify Library `Artists | Albums | Composers` switching & persistence, Album sorting by year, Artist discography section grouping (with empty sections hidden), Default edition routing & Editions switcher, and Composer CRUD/linking.
- Desktop `the_interface_and_the_app_have_the_same_commands` test passes.
- `svelte-check`, `prettier --check`, `vitest run`, and `vite build` pass with zero warnings.

## Verification Commands
```bash
npm --prefix apps/web run check
npm --prefix apps/web run test
npm --prefix apps/web run build
cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
```
