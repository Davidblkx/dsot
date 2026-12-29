# Task 004: Web Storage Dashboard, Folder Import & Devices/Sync Views

- **Milestone Index:** [work/tasks/m6/index.md](./index.md)
- **Parent Plan:** [Plan 006: Milestone 6](../../plans/006-milestone-6-web-and-desktop-apps.md)
- **Depends On:** [Task 001](./001-design-tokens-and-web-scaffold.md)

---

## Objective

Implement the **Storage & Files** management view (volume health/priority/mode dashboard, Scan, Organize with dry-run preview, Import folder with native picker support in Desktop, Blob cache) and the **Devices & Sync** view (local identity, pairing ticket generation, pair with ticket, unpair, on-demand sync) in `apps/web`.

---

## Files & Modules in Scope

- `apps/web/src/routes/StorageView.svelte` *(new)* — Volume cards (`StorageHealth` badge, `priority`, `read_only`/`managed`, `no_metadata`, file count), Scan button, Organize modal (dry-run preview first, then apply), Import Folder modal (uses `client.pickFolder()` when `capabilities.canPickNativeFolder` is true, or text path input in Web, with optional provider & release ID override + `write_tags` toggle), and Blob Cache stats + Prune.
- `apps/web/src/routes/DevicesView.svelte` *(new)* — Local device card (`name`, `endpoint_id`, listening addresses), **Generate Pairing Ticket** (copyable `dsot1...`), **Pair Device** input form, paired devices table with unpair confirmation, and **Sync Now** (single peer or all peers) displaying sync stats.
- `apps/web/src/App.svelte` — Wire `/storage` and `/devices` routes.

### Explicit Non-Goals

- Do **not** implement Settings (`config.toml`) or API tokens UI (Task 005).

---

## Detailed Requirements

1. **Storage & Organize Safety:**
   - **Organize** must always run `dry_run: true` first and display the planned file moves/renames before enabling the **Apply Changes** button!
   - **Import Folder** clearly shows imported albums, skipped files, and any items routed to Inbox (linking directly to `/inbox`).
2. **Devices & Sync:**
   - Gracefully handles HTTP-only server mode (when `network.enabled === false` and no Iroh node is running) by showing a clear status badge instead of an unhandled error.
   - Displays sync results (cells sent/received, blobs fetched) cleanly.

---

## Acceptance Criteria

- [ ] Storage volume cards render health, priority, mode, and `no_metadata` badges accurately.
- [ ] Organize enforces dry-run preview before apply; Import Folder uses `pickFolder()` when available and falls back to path input in Web mode.
- [ ] Devices view generates/copies pairing tickets, pairs/unpairs devices, and triggers sync with result summary.
- [ ] Unit tests cover Storage and Devices views; `check`, `test`, and `build` pass cleanly.

---

## Verification

```bash
npm --prefix apps/web run check
npm --prefix apps/web run test
npm --prefix apps/web run build
```
