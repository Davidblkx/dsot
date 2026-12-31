# Task 005: Web & Desktop UI Fixes (Modal Height, Wide Screen), Library Card View & Activity Drawer

- **Index:** [work/tasks/m14/index.md](./index.md)
- **Parent Plan:** [Plan 014](../../plans/014-milestone-14-artist-aggregator-library-polish.md)
- **Depends On:** [Task 004](./004-cli-http-desktop-and-ffi-m14.md)

## Scope

### In Scope
1. **Fix Report / Modal dialog height ([#1](https://github.com/Davidblkx/dsot/issues/1)):**
   - In `apps/web/src/components/Modal.svelte`, set `height: fit-content; margin: auto; align-content: start;` on `dialog` / `dialog[open]` so WebKitGTK (Linux/macOS Tauri desktop) and all browsers size modals to their content rather than stretching to full viewport height.
2. **Fix wide-screen layout ([#2](https://github.com/Davidblkx/dsot/issues/2)):**
   - In `apps/web/src/components/AppShell.svelte`, center `main` (`width: 100%; max-width: 1120px; margin-inline: auto;`).
   - Add a wider centered max-width (e.g. `max-width: 1800px`) on `main` when on the Library route (`/`) so the card grid takes full advantage of ultrawide monitors while Settings/forms keep a comfortable reading width.
3. **Library Card/Grid View ([#3](https://github.com/Davidblkx/dsot/issues/3)):**
   - Update `Artist` / `ArtistSummary` client types in `apps/web/src/lib/client/types.ts` to include `release_count: number` (and update test fakes in `apps/web/tests/fakes.ts`).
   - In `apps/web/src/routes/LibraryView.svelte`, add a **List / Grid** view toggle persisted in `localStorage` (`dsot.library.view`, defaulting to `'list'`).
   - Grid mode renders a wrapping responsive card grid showing each artist's **name** and **release count** (`plural(artist.release_count, 'release')`), clickable to `/artists/{id}`.
4. **Header Activity / Tasks Drawer:**
   - Extend `DsotClient` (`http.ts`, `tauri.ts`, `index.ts`, `types.ts`) with `listTasks()`, `cancelTask(id)`, and `clearFinishedTasks()`.
   - Add a header button in `apps/web/src/components/AppShell.svelte` (always visible on desktop and mobile) with a live running-task count badge (polling every ~1.5s while any task is running, slower/on-open when idle).
   - Create `apps/web/src/components/ActivityModal.svelte` (using `Modal.svelte`):
     - Shows **Running** tasks with progress bar (determinate `completed / total` when `total != null`, indeterminate otherwise), `completed / total` label + unit, `detail`, `bytes_transferred` (formatted), elapsed time, and a **Cancel** button (when `cancellable`).
     - Shows **Recent** finished (`completed`, `failed`, `cancelled`) tasks with status badges, error text if failed, and a **Clear finished** button.
     - Empty state when no tasks have run yet.

### Non-Goals
- Artist Aggregator UI (Task 006).
- Android UI changes (Task 007).

## Acceptance Criteria & Edge Cases
- `Modal.svelte` styles explicitly prevent full-height stretching (`height: fit-content; margin: auto`).
- `AppShell.svelte` centers `main` on wide viewports and expands width on the Library route.
- Library List / Grid toggle switches cleanly, persists across re-mounts via `localStorage`, and renders artist name + release count on cards.
- Activity drawer displays running & finished tasks, invokes `cancelTask(id)` on Cancel, invokes `clearFinishedTasks()` on Clear, and updates the header badge count cleanly.
- Vitest tests cover Library List/Grid toggle + persistence and Activity drawer progress/cancel/clear.

## Verification Commands
```bash
npm --prefix apps/web run check
npm --prefix apps/web run test
npm --prefix apps/web run build
```
