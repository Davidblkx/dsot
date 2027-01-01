# Task 005: Web & Desktop "Create Edition from Catalog" (Virtual Editions) UI & Docs

- **Index:** [work/tasks/m16/index.md](./index.md)
- **Parent Plan:** [Plan 016](../../plans/016-milestone-16-album-first-library-model.md)
- **ADR:** [ADR 009: Album-First Library Model, Virtual Editions, and Composers](../../../docs/adr/009-album-first-library-model.md)
- **Depends On:** [Task 003](./003-cli-http-desktop-and-ffi-m16.md), [Task 004](./004-web-desktop-library-switcher-discography-and-composers.md)

## Scope

### In Scope
1. **Virtual Edition Modal (`apps/web/src/components/VirtualEditionModal.svelte` *(new)* + `ReleaseView.svelte`):**
   - Add a **"Create edition from catalog"** button on `ReleaseView.svelte` (hidden on releases that are already virtual, or clearly explained).
   - **Step 1 — Pick a catalog edition:**
     - Calls `client.editionCandidates(releaseId)` and lists candidates **oldest-first**, showing year/date, country/region badge, track count, format, label, and provider.
     - Surfaces any partial provider warnings without blocking healthy results.
   - **Step 2 — Preview & map tracks:**
     - Selecting a candidate calls `client.previewVirtualEdition(releaseId, provider, external_id)`.
     - Displays each catalog track alongside its auto-matched source track/recording (confidence badge: exact / likely / unmatched) and a `<select>` dropdown allowing the user to manually map or override any track to any source track (or leave unlinked).
     - Includes a **"Set as default edition for this album"** checkbox (checked by default) and a clear note that existing audio files are reused without copying.
   - **Step 3 — Create:**
     - Calls `client.createVirtualEdition(...)`, closes the modal, and navigates to the newly created virtual edition (which shows its **"Virtual edition"** badge and playable tracks!).
2. **Vitest tests (`apps/web/tests/`):**
   - Cover candidate listing (oldest-first), track preview with auto-match + manual track override, creating with `set_as_default = true`, and displaying the virtual edition badge.
3. **Documentation (`docs/`):**
   - Update user guides (`docs/guide/` — explain Albums vs. Album Releases/Editions, original release year, default editions, creating virtual/original editions from deluxe releases, discography sections & "Appears On", and Classical Composers).
   - Update `docs/reference/cli.md` (`dsot composer`, `dsot album`, `dsot release create-edition`) and `docs/reference/http-api.md` (all new M16 endpoints).

### Non-Goals
- Android UI changes (Task 006).

## Acceptance Criteria & Edge Cases
- Unmatched tracks are clearly highlighted and can be manually mapped before creating.
- Provider failures show a helpful warning without crashing the modal.
- All relative Markdown links under `docs/` resolve cleanly.
- `svelte-check`, `prettier --check`, `vitest run`, and `vite build` pass with zero warnings.

## Verification Commands
```bash
npm --prefix apps/web run check
npm --prefix apps/web run test
npm --prefix apps/web run build
```
