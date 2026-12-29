# Task 002: Web Auth/Setup, Library Browsing & Global FTS5 Search

- **Milestone Index:** [work/tasks/m6/index.md](./index.md)
- **Parent Plan:** [Plan 006: Milestone 6](../../plans/006-milestone-6-web-and-desktop-apps.md)
- **Depends On:** [Task 001](./001-design-tokens-and-web-scaffold.md)

---

## Objective

Implement the **First-Run Password Setup** and **Login** views (Web mode), global instant **FTS5 Search**, and full **Library browsing & CRUD** (Artists → Release Groups → Releases → Recordings/Tracks) in `apps/web`.

---

## Files & Modules in Scope

- `apps/web/src/routes/SetupView.svelte` *(new)* — First-run password creation (`POST /api/v1/auth/setup`) shown when `health.setup_required === true`.
- `apps/web/src/routes/LoginView.svelte` *(new)* — Password login (`POST /api/v1/auth/login`) shown when `auth_required && !authenticated`.
- `apps/web/src/components/SearchBar.svelte` & `apps/web/src/routes/SearchView.svelte` *(new)* — Global search bar (`/` shortcut, debounced FTS5 `client.search(q)`) showing grouped Artists, Release Groups, Releases, and Recordings.
- `apps/web/src/routes/LibraryView.svelte` & `apps/web/src/routes/ArtistDetailView.svelte` *(new)* — Artists list, Artist detail (aliases, release groups, releases, tracks), and create/edit/delete modals.
- `apps/web/src/App.svelte` — Wire auth gate (`SetupView` / `LoginView` / `AppShell`) and Library/Search routes.

### Explicit Non-Goals

- Do **not** implement Catalog, Inbox, Storage, Devices, or Settings views (Tasks 003–005).

---

## Detailed Requirements

1. **First-Run Setup (`SetupView.svelte`):**
   - Shown automatically in Web mode when `health.setup_required === true`.
   - Password + Confirm Password inputs, client-side validation (min 8 chars, passwords match), clear error display on `400`/`409`.
   - On success, transitions straight into the authenticated app (no extra login step needed!).
2. **Login & Logout (`LoginView.svelte`):**
   - Single-owner password input, clear inline error on `401`, Logout button in `AppShell` footer (hidden in Desktop in-process mode where `capabilities.supportsAuth === false`).
3. **Global FTS5 Search:**
   - Accessible from the top bar on every page; pressing `/` focuses search; debounced (200ms) query; clicking any result navigates directly to its detail view.
4. **Library Browsing & CRUD:**
   - Artists list with filter/sort and **+ Add Artist** modal.
   - Artist detail view showing aliases (with add alias), release groups, releases (expandable tracklists with disc/track numbers and durations), edit artist, and delete with confirmation.

---

## Acceptance Criteria

- [ ] First-run Setup, Login, and Logout flows work cleanly against a mocked `DsotClient` in Vitest tests.
- [ ] Global FTS5 search renders grouped results and handles empty/error states gracefully.
- [ ] Artists list, Artist detail (aliases, release groups, releases, tracks), and create/edit/delete modals work cleanly via `DsotClient`.
- [ ] `npm --prefix apps/web run check && npm --prefix apps/web run test && npm --prefix apps/web run build` pass.

---

## Verification

```bash
npm --prefix apps/web run check
npm --prefix apps/web run test
npm --prefix apps/web run build
```
