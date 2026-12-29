# Task 001: Shared Design Tokens, `apps/web` Scaffold & Dual `DsotClient`

- **Milestone Index:** [work/tasks/m6/index.md](./index.md)
- **Parent Plan:** [Plan 006: Milestone 6](../../plans/006-milestone-6-web-and-desktop-apps.md)
- **Depends On:** Milestone 5 complete

---

## Objective

Create the platform-agnostic DSOT design token file (`docs/design/tokens.json`), scaffold `apps/web` (TypeScript + Svelte 5 + Vite + Vitest), build the responsive navigation shell, and implement the `DsotClient` interface with both `HttpDsotClient` and `TauriDsotClient` adapters.

---

## Files & Modules in Scope

- `docs/design/tokens.json` *(new)* — Canonical DSOT color palette (dark-first warm studio theme + crisp light theme), typography, spacing, radii, elevation, and responsive breakpoints.
- `apps/web/package.json`, `vite.config.ts`, `tsconfig.json`, `svelte.config.js`, `index.html` *(new)* — Static SPA build outputting `apps/web/dist/`.
- `apps/web/src/styles/tokens.css` & `apps/web/src/styles/global.css` *(new)* — CSS custom properties matching `docs/design/tokens.json` (`data-theme="dark" | "light"`).
- `apps/web/src/lib/client/types.ts` *(new)* — Typed DTOs matching Milestone 5's `/api/v1/*` JSON schemas.
- `apps/web/src/lib/client/index.ts` *(new)* — `DsotClient` interface, `ClientCapabilities`, and runtime factory (`window.__TAURI_INTERNALS__` → `TauriDsotClient`, else `HttpDsotClient`).
- `apps/web/src/lib/client/http.ts` *(new)* — `HttpDsotClient` (`credentials: 'same-origin'`, typed `ApiError`, `onUnauthorized` hook).
- `apps/web/src/lib/client/tauri.ts` *(new)* — `TauriDsotClient` calling `@tauri-apps/api/core::invoke` + optional native folder picker (`pickFolder()`).
- `apps/web/src/lib/stores/auth.svelte.ts` & `apps/web/src/lib/stores/theme.svelte.ts` *(new)* — Reactive auth bootstrap (`health()` → `setup_required` / `authenticated`) and theme persistence (`localStorage`).
- `apps/web/src/App.svelte` & `apps/web/src/components/AppShell.svelte` *(new)* — Responsive shell (collapsible sidebar + global search slot on desktop/tablet; bottom nav bar on `< 640px` mobile web) + client-side router with placeholder route stubs for Tasks 002–005.

### Explicit Non-Goals

- Do **not** implement the full feature screens yet (Tasks 002–005 fill in each route).
- Do **not** scaffold `apps/desktop` yet (Task 006).

---

## Detailed Requirements

1. **Design Tokens (`docs/design/tokens.json`):**
   - Include dark and light surface hierarchy (`bg`, `surface`, `surfaceElevated`, `border`, `textPrimary`, `textSecondary`, `accent`, `accentHover`, `success`, `warning`, `error`, `info`), typography (`fontSans`, `fontMono`, scale), spacing (`4px` base grid), and border radii.
2. **`DsotClient` Interface (`src/lib/client/index.ts`):**
   - Covers every Milestone 5 API capability: `health`, `setupPassword`, `login`, `logout`, `listTokens`, `createToken`, `revokeToken`, `search`, library CRUD (`artists`, `releaseGroups`, `releases`, `recordings`, `tracks`), `catalogProviders`, `catalogSearch`, `catalogImport`, inbox lifecycle, `storageStatus`, `storageScan`, `storageOrganize`, `listFiles`, `importDirectory`, `cacheStats`, `cachePrune`, `listDevices`, `createInvite`, `pairDevice`, `unpairDevice`, `syncNow`, `getConfig`, `patchConfig`, and optional `pickFolder(): Promise<string | null>`.
3. **`HttpDsotClient`:**
   - Parses `{ "error": { "code", "message" } }` into a typed `ApiClientError(status, code, message)`.
   - Invokes `onUnauthorized` callback on `401` so the UI cleanly returns to the Login screen.
4. **Unit Tests (Vitest):**
   - Test `HttpDsotClient` request paths, JSON body serialization, error envelope parsing, and `401` callback behavior with mocked `fetch`.
   - Test `auth` store state transitions (`loading` → `setup` when `setup_required: true`, `login` when `auth_required && !authenticated`, `ready` when authenticated or desktop mode).

---

## Acceptance Criteria

- [ ] `docs/design/tokens.json` is valid JSON and `apps/web/src/styles/tokens.css` defines all matching CSS variables for dark and light themes.
- [ ] `npm --prefix apps/web run check`, `npm --prefix apps/web run test`, and `npm --prefix apps/web run build` all pass cleanly.
- [ ] `apps/web/dist/index.html` is produced as a static SPA with zero server-side runtime dependencies.

---

## Verification

```bash
npm --prefix apps/web run check
npm --prefix apps/web run test
npm --prefix apps/web run build
```
