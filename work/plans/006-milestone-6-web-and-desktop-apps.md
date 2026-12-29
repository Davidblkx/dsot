# Plan 006: Milestone 6 — Shared Design System, Svelte Web UI (`apps/web`), Tauri v2 Desktop (`apps/desktop`), and Docker Web Bundle

- **Status:** Approved
- **Tasks:** [work/tasks/m6/index.md](../tasks/m6/index.md)
- **References:**
  - [README.md](../../README.md) (North Star)
  - [ADR 002: Layered, Resilient Device Configuration](../../docs/adr/002-configuration.md)
  - [ADR 007: Multi-Binary Architecture, HTTP REST API, and Auth](../../docs/adr/007-multi-binary-architecture-http-api-and-auth.md)
  - [Plan 005: Milestone 5 — Server API & Foundations](./005-milestone-5-server-api-and-foundations.md)

## Goal

Build the shared DSOT visual design system (`docs/design/tokens.json`), the static **Web UI (`apps/web`, TypeScript + Svelte + Vite)**, the cross-platform **Desktop app (`apps/desktop`, Tauri v2 for macOS, Windows, and Linux)** sharing 100% of `apps/web`'s UI with direct in-process `dsot-core`, and update the `Dockerfile` + release zip packaging so Docker and `dsot web install` bundle the real Web UI out of the box.

### Definition of Done

1. `docs/design/tokens.json` defines DSOT's canonical color palette (dark-first + light theme), typography scale, spacing, radii, and elevation tokens, compiled into CSS variables for `apps/web` (and ready for `apps/android` in M7).
2. `apps/web` builds a clean static SPA (`dist/`) talking through a single `DsotClient` TypeScript interface with two adapters:
   - `HttpDsotClient` (for browser / Docker / `dsot serve --http`, supporting first-run password setup, cookie login/logout, and API token management).
   - `TauriDsotClient` (for in-process desktop commands, plus optional remote-server mode).
3. Both Web and Desktop support the full initial feature set:
   - **First-Run Setup & Login** (Web mode: detects `health.setup_required` → "Create Password" screen → lands directly in app)
   - **Library & Search** (global instant FTS5 search, Artists → Release Groups → Releases → Tracks browsing + manual CRUD)
   - **Catalog Search & Import** (Deezer / MusicBrainz / Discogs search and one-click import)
   - **Storage & Folder Import** (volume health/priority/mode dashboard, Scan, Organize dry-run preview & apply, folder Import with provider override, native OS folder picker in Desktop)
   - **Inbox** (pending/resolved/failed tabs, M4 catalog suggestions, resolve/fail/reopen/delete)
   - **Devices & Sync** (this device info, generate pairing ticket, pair with ticket, on-demand sync with live stats)
   - **Settings (`config.toml` Editor)** (comment-preserving form over `ConfigEditor` / `PATCH /api/v1/config`, showing `ConfigWarning` banners, editing device, log level/file, network/relays, catalog providers, local & S3 storages, and HTTP settings)
4. `apps/desktop` (Tauri v2) runs `dsot-core` directly in-process (SQLite, Iroh P2P, `LocalStorage`, `ProviderChain`, `ConfigEditor`, dual console+file `fern` logging) with native OS folder pickers and compiles cleanly on Linux/macOS/Windows without requiring a separate background daemon.
5. `apps/web` produces a deterministic `dsot-web-v<version>.zip` + `.sha256` verified by `dsot web install`, and `Dockerfile` adds a Node build stage that bundles `apps/web/dist` into `/opt/dsot/web`.

### Explicit Non-Goals (Deferred to M7 / Playback)

- Native Android app & UniFFI bindings (`crates/ffi`, `apps/android`) — **Milestone 7**
- Audio playback bar / streaming endpoints — **Playback milestone**
- Cover art image caching & waveform rendering — **Playback / Artwork milestone**
- Automated app-store signing / notarization CI — Release engineering follow-up

---

## Phase 1: Shared Design System (`docs/design/tokens.json`)

**Files:** `docs/design/tokens.json`, `apps/web/src/styles/tokens.css`

- Define a cohesive, studio-inspired DSOT visual identity (warm charcoal dark theme by default + crisp paper light theme, amber/vinyl-gold primary accent, semantic status colors for storage health `healthy`/`degraded`/`offline` and inbox states, monospace accents for MBIDs/hashes/paths).
- Keep `tokens.json` platform-agnostic (standard W3C Design Token JSON shape) so `apps/web` consumes it as CSS custom properties and `apps/android` (M7) maps the exact same values into Compose `MaterialTheme`.
- Define responsive breakpoints (`compact` < 640px mobile web, `medium` 640–1024px tablet, `expanded` > 1024px desktop).

---

## Phase 2: `apps/web` Scaffold & Dual `DsotClient` Transport Layer

**Directory:** `apps/web/` (TypeScript + Svelte 5 + Vite, strict `tsc --noEmit`, ESLint/Prettier)

- `src/lib/client/types.ts` — Strongly typed DTOs mirroring `dsot-core` / `/api/v1/*` JSON schemas (`HealthResponse`, `Artist`, `ReleaseGroup`, `Release`, `Recording`, `Track`, `SearchResults`, `CatalogCandidate`, `InboxItem`, `StorageVolumeStatus`, `AudioFile`, `DeviceSummary`, `SyncReport`, `ConfigResponse`, `ConfigPatch`).
- `src/lib/client/index.ts` — `DsotClient` interface + runtime detector (`window.__TAURI_INTERNALS__` → `TauriDsotClient`, else `HttpDsotClient`), plus a small `Capabilities` flag (`canPickNativeFolder`, `supportsAuth`, `mode: 'web' | 'desktop'`).
- `src/lib/client/http.ts` — `HttpDsotClient` using `fetch` with `credentials: 'same-origin'`, typed `ApiError` handling, and automatic redirect to Login/Setup on `401`.
- `src/lib/client/tauri.ts` — `TauriDsotClient` invoking `@tauri-apps/api/core::invoke(...)` and `@tauri-apps/plugin-dialog` for native folder selection.
- `src/lib/stores/auth.svelte.ts` — Reactive auth state bootstrapped from `client.health()`:
  - If `mode === 'desktop'`: skips login screen directly into app.
  - If `mode === 'web'` and `setup_required === true`: renders **First-Run Setup** ("Welcome to DSOT — create a password for this server").
  - If `mode === 'web'` and `auth_required && !authenticated`: renders **Login**.

---

## Phase 3: Core Feature Views (`apps/web/src/routes/`)

Responsive shell: collapsible left sidebar + top global search bar on desktop/tablet; bottom navigation bar on mobile web.

1. **Auth & Setup Views:**
   - First-run password creation (password + confirmation, min 8 chars, calls `POST /api/v1/auth/setup` and enters app immediately).
   - Login screen (`POST /api/v1/auth/login`) + Logout button in sidebar footer.
2. **Library & Global Search:**
   - Instant FTS5 search (`/` keyboard shortcut) showing grouped Artists, Release Groups, Releases, and Recordings.
   - Artists list + detail view (aliases, release groups, releases, tracklists) + "Add Artist / Release" modals.
3. **Catalog Search & Import:**
   - Search across enabled providers (Deezer, MusicBrainz, Discogs) with optional provider filter; preview track count/year/country/provider badge and click **Import** (`POST /api/v1/catalog/import`).
4. **Storage & File Management:**
   - Volume cards showing `StorageHealth` badge (`healthy`, `degraded`, `offline`), `priority`, `mode` (`read_only` / `managed`), `no_metadata` badge, and file count.
   - Actions: **Scan**, **Organize** (with mandatory dry-run diff preview before applying!), **Import Folder** (uses native folder picker in Desktop, path input in Web, optional provider & release ID override), and **Blob Cache** stats + Prune.
5. **Inbox:**
   - Filter tabs (`Pending`, `Resolved`, `Failed`), quick-add note/item, M4 suggested releases list with one-click **Resolve**, plus Fail / Reopen / Delete actions.
6. **Devices & Sync:**
   - Local device card (name, Iroh `endpoint_id`, addresses), **Generate Pairing Ticket** (copyable `dsot1...` string), **Pair Device** input, paired devices table with unpair, and **Sync Now** (single peer or all peers) displaying cell/blob stats.
7. **Settings (`config.toml` Editor):**
   - Displays any active `ConfigWarning`s prominently at the top.
   - Organized tabs: **General & Logging** (`device.name`, `log.level`, `log.file`), **Network** (`enabled`, `relay_enabled`, `relay_urls`, `peer_priority`), **Catalog Providers** (drag/reorder `providers`, toggle Deezer/Discogs/MB, set Discogs token without overwriting redacted placeholders), **Storage Volumes** (add/edit/remove local & S3 volumes, `cache_max_mb`), and **Server & API Tokens** (HTTP settings + create/list/revoke Bearer tokens in Web mode).
   - Saves via `ConfigPatch` (preserving `config.toml` comments) and surfaces a clean banner if `restart_required === true`.

---

## Phase 4: Tauri v2 Desktop App (`apps/desktop/`)

**Directory:** `apps/desktop/src-tauri/` (kept out of root `[workspace].members` or explicitly isolated so `cargo test --workspace` stays fast and never requires WebKitGTK on headless servers; tested via `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml`).

- Initializes `dsot-core` directly on startup:
  - Loads `DsotConfig` via `ConfigLoadOptions::from_system()`.
  - Initializes dual logging via `dsot_core::logging::init` (stderr + `config.log.file`).
  - Opens `DeviceIdentity` + `DsotStore` (`SharedStore`), prepares default volume, and starts `DsotNode` (when `network.enabled`).
- Exposes thin Tauri commands (`commands/library.rs`, `commands/catalog.rs`, `commands/storage.rs`, `commands/devices.rs`, `commands/config.rs`) calling `dsot-core` services directly—zero SQL or duplicated business logic!
- Configures Tauri capabilities & `tauri-plugin-dialog` for native OS folder picking (macOS, Windows, Linux).
- Points `tauri.conf.json` `frontendDist` to `../../web/dist` and `devUrl` to `http://localhost:5173`.
- Optional "Remote Server Mode" preference in Desktop settings to point `DsotClient` at a remote `dsot serve --http` URL instead of local `dsot-core`.

---

## Phase 5: Zip Release Packaging & Docker Multi-Stage Web Integration

- `apps/web/package.json` script `npm run package:zip` builds `dist/` and outputs `dist-bundle/dsot-web-v<version>.zip` + `dsot-web-v<version>.zip.sha256`.
- Integration test verifies `dsot web install --file <zip> --sha256 <hash>` extracts the real Svelte build cleanly and `dsot serve --http` serves it at `/`.
- Update `Dockerfile` to add a `node:22-slim` stage (`web-builder`) running `npm ci && npm run build`, copying `/app/apps/web/dist` into `/opt/dsot/web` in the runtime image so `docker compose up` serves the full Web UI out of the box!

---

## Verification Matrix

1. **Frontend Typecheck & Unit Tests:** `npm --prefix apps/web run check`, `npm --prefix apps/web run test` (Vitest tests for `HttpDsotClient`, first-run setup flow, auth redirect on 401, and `ConfigPatch` form serialization).
2. **Production Build & Zip Install:** `npm --prefix apps/web run build` + `package:zip` verified offline against `dsot web install`.
3. **Desktop Rust Check:** `cargo clippy --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings` and unit tests for Tauri command handlers (where testable without WebView).
4. **Docker Build:** Multi-stage `Dockerfile` builds both `dsot` binary and `apps/web` bundle cleanly.

---

## Proposed Task Breakdown (`work/tasks/m6/` — After Plan Approval)

1. `001-design-tokens-and-web-scaffold.md` — `docs/design/tokens.json`, Svelte 5 + Vite + TS scaffold, responsive layout shell, and `DsotClient` (`HttpDsotClient` + `TauriDsotClient`).
2. `002-web-auth-setup-library-and-search.md` — First-run password setup, login/logout, global FTS5 search, and Artists/Releases/Tracks browsing + CRUD.
3. `003-web-catalog-and-inbox.md` — Multi-provider catalog search/import and Inbox triage views.
4. `004-web-storage-files-and-devices.md` — Storage dashboard, scan/organize/import folder flows, blob cache, and device pairing/sync UI.
5. `005-web-settings-config-editor.md` — Comment-preserving `config.toml` settings UI, `ConfigWarning` banners, and API token management.
6. `006-tauri-desktop-app.md` — `apps/desktop` (Tauri v2) in-process `dsot-core` backend, native folder picker, and macOS/Windows/Linux bundle config.
7. `007-web-zip-packaging-and-docker-bundle.md` — `dsot-web-v<version>.zip` + `.sha256` packaging, `dsot web install` smoke test, and `Dockerfile` Node build stage.
