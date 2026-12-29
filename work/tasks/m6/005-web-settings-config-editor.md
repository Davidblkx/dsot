# Task 005: Web Settings (`config.toml` Editor) & API Token Management

- **Milestone Index:** [work/tasks/m6/index.md](./index.md)
- **Parent Plan:** [Plan 006: Milestone 6](../../plans/006-milestone-6-web-and-desktop-apps.md)
- **Depends On:** [Task 001](./001-design-tokens-and-web-scaffold.md)

---

## Objective

Implement the **Settings** view in `apps/web` backed by `ConfigEditor` (`GET/PATCH /api/v1/config` or Tauri in-process commands) so users can safely edit `config.toml` from the UI without losing comments or accidentally overwriting redacted secrets, plus manage HTTP Bearer API tokens in Web mode.

---

## Files & Modules in Scope

- `apps/web/src/routes/SettingsView.svelte` *(new)* — Tabbed settings page: **General & Logging**, **Network**, **Catalog Providers**, **Storage Volumes**, and **Server & API Tokens** (plus **Appearance** theme toggle).
- `apps/web/src/lib/config/patch.ts` *(new)* — Pure helper computing minimal `ConfigPatch` diffs from form state, explicitly stripping untouched/redacted secret fields so `"[REDACTED]"` is NEVER submitted!
- `apps/web/src/App.svelte` — Wire `/settings` route.

### Explicit Non-Goals

- Do **not** edit `config.toml` directly from the browser—always go through `DsotClient.getConfig` / `patchConfig`.

---

## Detailed Requirements

1. **Warnings & Restart Banner:**
   - Render any `ConfigWarning`s returned by `getConfig()` in a clear warning banner at the top of Settings.
   - When `patchConfig()` returns `restart_required: true`, show a clear info banner explaining which settings take effect on restart.
2. **Comment-Preserving Minimal Diffs (`patch.ts`):**
   - Only include fields the user actually modified in `ConfigPatch`.
   - Secret fields (`catalog.discogs.token`, S3 `access_key` / `secret_key`) show a placeholder (`••••••••` when set) and are **omitted** from `ConfigPatch` unless the user explicitly types a new value!
   - Optional clearable fields (`log.file`, `musicbrainz.contact`, `http.web_dir`, etc.) send explicit clear semantics when emptied.
3. **Storage Volume Editor:**
   - Supports adding, editing, and removing `[storage.local.<name>]` (with native `pickFolder()` button in Desktop!) and `[storage.s3.<name>]` volumes (`priority`, `mode`, `no_metadata`, `layout`, `bucket`, `endpoint`, `region`, `prefix`, credentials).
4. **API Tokens (Web Mode only — `capabilities.supportsAuth === true`):**
   - List existing tokens (`name`, `created_at_ms`, `last_used_ms`), create a new token (displaying the raw `dsot_tok_...` **once** in a copyable modal with a clear warning), and revoke tokens.

---

## Acceptance Criteria

- [ ] `patch.ts` unit tests prove untouched fields and redacted secrets are never sent in `ConfigPatch`, while changed/cleared fields produce exact patches.
- [ ] Settings UI renders `ConfigWarning`s, saves patches cleanly, and displays `restart_required` feedback.
- [ ] API token create/copy-once/list/revoke works cleanly in Web mode and is hidden in Desktop in-process mode.
- [ ] `npm --prefix apps/web run check && npm --prefix apps/web run test && npm --prefix apps/web run build` pass.

---

## Verification

```bash
npm --prefix apps/web run check
npm --prefix apps/web run test
npm --prefix apps/web run build
```
