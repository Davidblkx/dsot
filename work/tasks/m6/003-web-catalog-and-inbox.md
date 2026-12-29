# Task 003: Web Catalog Search/Import & Inbox Triage Views

- **Milestone Index:** [work/tasks/m6/index.md](./index.md)
- **Parent Plan:** [Plan 006: Milestone 6](../../plans/006-milestone-6-web-and-desktop-apps.md)
- **Depends On:** [Task 001](./001-design-tokens-and-web-scaffold.md)

---

## Objective

Implement the **Catalog Search & Import** view (Deezer, MusicBrainz, Discogs) and the **Inbox** triage view (pending/resolved/failed items + Milestone 4 suggested release resolution) in `apps/web`.

---

## Files & Modules in Scope

- `apps/web/src/routes/CatalogView.svelte` *(new)* — Provider selector (`All (chain)` or specific enabled provider from `client.catalogProviders()`), artist + album/query inputs, candidate cards (provider badge, year, country, track count, barcode), and one-click **Import** button (`client.catalogImport`).
- `apps/web/src/routes/InboxView.svelte` *(new)* — Status filter tabs (`Pending`, `Resolved`, `Failed`), quick-add inbox item form, suggested catalog releases list (with provider tags like `deezer:...`, `musicbrainz:...`, `discogs:...`), and Resolve / Fail / Reopen / Delete actions.
- `apps/web/src/App.svelte` — Wire `/catalog` and `/inbox` routes (including pending inbox count badge in navigation if lightweight).

### Explicit Non-Goals

- Do **not** implement Storage, Devices, or Settings views (Tasks 004–005).

---

## Detailed Requirements

1. **Catalog Search & Import:**
   - Displays enabled providers cleanly and warns if a provider (e.g., Discogs) is disabled or missing a token (linking to Settings).
   - Shows loading state, per-card **Import** button with imported confirmation badge & link to the imported release/artist in Library.
2. **Inbox Triage:**
   - Filterable by `pending`, `resolved`, `failed`, or `all`.
   - When an inbox item carries Milestone 4 suggested releases (`provider:id`), render one-click **Import & Resolve** (or **Resolve**) actions alongside manual resolve/fail/reopen/delete.

---

## Acceptance Criteria

- [ ] Catalog search queries `DsotClient.catalogSearch`, displays provider badges, and imports candidates via `DsotClient.catalogImport`.
- [ ] Inbox lists items by status, supports creating new items, resolving/failing/reopening/deleting, and surfaces M4 suggested releases.
- [ ] Unit tests cover Catalog and Inbox interactions with a mocked `DsotClient`.
- [ ] `npm --prefix apps/web run check && npm --prefix apps/web run test && npm --prefix apps/web run build` pass.

---

## Verification

```bash
npm --prefix apps/web run check
npm --prefix apps/web run test
npm --prefix apps/web run build
```
