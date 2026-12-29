# Plan 005: Milestone 5 — Logging, Config Editor, HTTP REST API + Auth, Web Bundle Installer, and Docker

- **Status:** Approved
- **Tasks:** [work/tasks/m5/index.md](../tasks/m5/index.md)
- **References:**
  - [README.md](../../README.md) (North Star)
  - [ADR 002: Layered, Resilient Device Configuration](../../docs/adr/002-configuration.md)
  - [ADR 003: Library-First Hybrid Runtime, Node Modes, and Iroh Relays](../../docs/adr/003-runtime-and-node-topology.md)
  - [ADR 007: Multi-Binary Architecture, HTTP REST API, and Auth](../../docs/adr/007-multi-binary-architecture-http-api-and-auth.md)

## Goal

Build the server and operational foundation required by all upcoming UIs (Web, Tauri Desktop, Docker): **dual console+file logging, comment-preserving `ConfigEditor`, the versioned HTTP REST API (`/api/v1/*`) inside `dsot serve`, single-owner Argon2id + session-cookie + Bearer-token authentication, `dsot web install` zip installer, and a production multi-stage `Dockerfile`.**

### Definition of Done

1. `log.level` and `log.file` work simultaneously (console stderr + optional append log file via `fern`), with quiet `iroh::protocol=error` by default.
2. `crates/core/src/config/edit.rs` provides a comment-preserving `ConfigEditor` (built on `toml_edit`) capable of updating device, log, network, storage, catalog, and HTTP settings in `config.toml` atomically without losing hand-written comments.
3. `dsot serve --http` starts an `axum` HTTP server exposing `/api/v1/*` for every core Milestone 1–4 capability: library entities (artists, release groups, releases, recordings, tracks), FTS5 search, catalog search/import (Deezer, MusicBrainz, Discogs), inbox, storage status/scan/remap/organize/import, paired devices & on-demand sync, and config read/update.
4. Authentication enforces Argon2id password login (`HttpOnly; SameSite=Strict` cookie) + Bearer API tokens (`POST /api/v1/auth/setup` first-run Web UI setup, `dsot http set-password`, `dsot http token create/list/revoke`, `DSOT_HTTP_PASSWORD`), locking all data routes in first-run setup mode and refusing non-loopback binds (`0.0.0.0`) with `auth_required = false`.
5. `dsot web install` downloads (or installs from local zip), verifies SHA-256, guards against zip-slip paths, and atomically extracts static Web UI assets into `<data_dir>/web/`; `dsot serve --http` serves them at `/` with SPA fallback (`index.html`).
6. A multi-stage `Dockerfile` + `docker-compose.yml` builds and runs `dsot serve --http` with `/data` and `/music` volumes cleanly.

### Explicit Non-Goals (Deferred to M6–M7)

- Building the Svelte Web UI (`apps/web`) and Tauri v2 Desktop app (`apps/desktop`) — **Milestone 6**
- Building `crates/ffi` (UniFFI) and the Kotlin/Compose Android app (`apps/android`) — **Milestone 7**
- Audio playback / streaming HTTP endpoints (`/api/v1/stream/*`) — Playback milestone
- Multi-user accounts / RBAC / OAuth2

---

## Phase 1: Dual Logging (`fern`) & `[http]` Configuration

**Modules:** `crates/core/src/logging.rs`, `crates/core/src/config/http.rs`, `apps/cli/src/main.rs`

- Add `fern` to workspace dependencies and implement `dsot_core::logging::init(level, file: Option<&Path>, console: bool)`:
  - Dispatches formatted timestamped log records to stderr (when `console = true`) AND to `log.file` (creating parent dirs, opening in append mode, when `Some(path)`).
  - Keeps `iroh::protocol=error` quiet unless level is `Debug` or `Trace` (and respects `RUST_LOG` if explicitly set).
- Add `[http]` section to `DsotConfig` (`crates/core/src/config/http.rs`):
  - `enabled: bool` (default `false`)
  - `bind: String` (default `"127.0.0.1:8080"`, validated as `SocketAddr`)
  - `auth_required: bool` (default `true`)
  - `secure_cookies: bool` (default `false`; set `true` when behind HTTPS reverse proxy)
  - `web_dir: Option<PathBuf>` (defaults to `<data_dir>/web`)
  - `web_release_url: Option<String>` (override default GitHub release zip URL)
  - Env overrides: `DSOT_HTTP_ENABLED`, `DSOT_HTTP_BIND`, `DSOT_HTTP_AUTH_REQUIRED`, `DSOT_HTTP_SECURE_COOKIES`, `DSOT_HTTP_WEB_DIR`, `DSOT_HTTP_PASSWORD` (for headless/Docker bootstrap).
- Wire `dsot_core::logging::init` in `apps/cli/src/main.rs` replacing `env_logger`.

---

## Phase 2: Comment-Preserving `ConfigEditor` (`crates/core/src/config/edit.rs`)

**Modules:** `crates/core/src/config/edit.rs`, `crates/core/src/files/remap.rs`

- Generalize `remap.rs`'s `toml_edit` atomic file updater into `ConfigEditor`:
  - `ConfigPatch` (structured partial update covering device name, log level/file, network settings/relays, catalog providers/enabled/base_urls/tokens, storage cache/local volumes/S3 backends, and HTTP settings).
  - Applies only provided fields to `toml_edit::DocumentMut`, preserving all `# comments`, whitespace, and unknown keys.
  - Validates the resulting document through `config::load` *before* atomically replacing `config.toml` (refusing to write a broken config!).
  - Supports adding/updating/removing `[storage.local.<name>]` and `[storage.s3.<name>]` entries cleanly.
  - Refactor `remap_local_volume` to reuse `ConfigEditor`'s atomic `toml_edit` writer.

---

## Phase 3: Single-Owner HTTP Auth (`apps/cli/src/http/auth.rs` & `dsot http`)

**Modules:** `apps/cli/src/http/auth.rs`, `apps/cli/src/commands/http.rs`

- Add `argon2` (pure Rust password hashing) to workspace dependencies (in `apps/cli`, keeping `dsot-core` lean!).
- Local auth store `<data_dir>/http_auth.json` (mode `0600` on Unix, atomic write, **completely outside `dsot.db` SQLite and never synced** — no passwords, API tokens, or session tokens are ever written to the database):
  - `password_hash: Option<String>` (Argon2id PHC string)
  - `api_tokens: Vec<StoredToken>` (`id: Uuid`, `name: String`, `hash: String` [BLAKE3 hex of raw token], `created_at_ms: i64`, `last_used_ms: Option<i64>`)
- Runtime session store (in-memory `RwLock<HashMap<[u8; 32], Session>>` with sliding TTL e.g. 7 days, storing BLAKE3 hashes of opaque 256-bit random session cookies).
- Bootstrap & CLI commands:
  - `dsot http set-password` (interactive masked prompt or `--stdin` / `DSOT_HTTP_PASSWORD` env for Docker).
  - `dsot http token create <NAME>` (prints raw `dsot_tok_...` once, stores BLAKE3 hash only).
  - `dsot http token list` / `dsot http token revoke <ID_OR_NAME>`.
- First-run Setup Mode & Bind safety rule:
  - If `!bind_addr.ip().is_loopback()` and `!config.http.auth_required`: refuse to start unless `--allow-insecure-no-auth` is passed!
  - If `config.http.auth_required` and no password or API tokens exist yet: start in **Setup Mode** (log a clear notice, lock all `/api/v1/*` data routes with `401`, report `setup_required: true` on `GET /api/v1/health`, and allow a single `POST /api/v1/auth/setup` request with `{ "password": "..." }` [min 8 chars] to hash and save the Argon2id password and immediately issue a `dsot_session` cookie). Once configured, `POST /api/v1/auth/setup` permanently returns `409 Conflict`.
- Auth middleware:
  - Public routes: `GET /api/v1/health`, `POST /api/v1/auth/setup` (only active while `setup_required == true`; returns `409` once configured), `POST /api/v1/auth/login`, and static Web UI assets (`/`, `/assets/*`, `index.html`) so the setup and login screens can render!
  - All other `/api/v1/*` routes require either a valid `dsot_session` cookie or `Authorization: Bearer <token>` (skipped only when bound to loopback AND `auth_required == false`).

---

## Phase 4: Versioned HTTP REST API (`/api/v1/*`) (`apps/cli/src/http/`)

**Modules:** `apps/cli/src/http/` (`mod.rs`, `auth.rs`, `library.rs`, `catalog.rs`, `files.rs`, `devices.rs`, `config.rs`, `static_web.rs`, `error.rs`)

- Add `axum` (and `tower-http` with `fs`/`cors`/`trace` if helpful) to `apps/cli/Cargo.toml`.
- Consistent JSON error envelope `{ "error": { "code": "...", "message": "..." } }` mapping `DsotError` cleanly to HTTP status codes (`400`, `401`, `404`, `409`, `422`, `500`).
- Endpoints (all calling `dsot-core` services via `SharedStore::with_async` / `DsotNode` — zero SQL in HTTP handlers!):
  - **Health & Auth:**
    - `GET /api/v1/health` (version, device name, `auth_required`, `setup_required`, `authenticated`)
    - `POST /api/v1/auth/setup` (one-time first-run password creation; returns `409` once configured)
    - `POST /api/v1/auth/login`, `POST /api/v1/auth/logout`, `GET /api/v1/auth/me`
    - `GET /api/v1/auth/tokens`, `POST /api/v1/auth/tokens`, `DELETE /api/v1/auth/tokens/{id}`
  - **Library & Search:**
    - `GET /api/v1/search?q=...`
    - `GET/POST /api/v1/artists`, `GET/PATCH/DELETE /api/v1/artists/{id}`, `POST /api/v1/artists/{id}/aliases`
    - `GET/POST /api/v1/release-groups`, `GET/DELETE /api/v1/release-groups/{id}`
    - `GET/POST /api/v1/releases`, `GET/DELETE /api/v1/releases/{id}`
    - `GET/POST /api/v1/recordings`, `GET/DELETE /api/v1/recordings/{id}`
    - `GET/POST /api/v1/tracks`, `DELETE /api/v1/tracks/{id}`
  - **Catalog Providers:**
    - `GET /api/v1/catalog/providers`
    - `GET /api/v1/catalog/search?q=...&artist=...&provider=...&limit=...`
    - `POST /api/v1/catalog/import` (`{ "release_ref": "deezer:302127" }`)
  - **Inbox:**
    - `GET/POST /api/v1/inbox`, `POST /api/v1/inbox/{id}/resolve`, `POST /api/v1/inbox/{id}/fail`, `POST /api/v1/inbox/{id}/reopen`, `DELETE /api/v1/inbox/{id}`
  - **Storage & Files:**
    - `GET /api/v1/storage/status`
    - `POST /api/v1/storage/scan` (`{ "volumes": [...], "force_prune": false }`)
    - `POST /api/v1/storage/organize` (`{ "volume": "default", "dry_run": false }`)
    - `GET /api/v1/files`, `GET /api/v1/files/{id}`, `POST /api/v1/files/import`, `POST /api/v1/files/{id}/pin`, `DELETE /api/v1/files/{id}/pin`, `GET /api/v1/files/cache`, `POST /api/v1/files/cache/prune`
  - **Devices & Sync:**
    - `GET /api/v1/devices` (this device info + paired devices)
    - `POST /api/v1/devices/invite` (generates one-time `PairingTicket`)
    - `POST /api/v1/devices/pair` (`{ "ticket": "dsot1..." }`)
    - `DELETE /api/v1/devices/{id}`
    - `POST /api/v1/sync` (`{ "target": null | "..." }`)
  - **Config:**
    - `GET /api/v1/config` (redacted `DsotConfig` + `warnings`)
    - `PATCH /api/v1/config` (applies `ConfigPatch` via `ConfigEditor`, returns updated redacted config)
- Wire HTTP server alongside Iroh `DsotNode` in `dsot serve [--http] [--bind <ADDR>] [--allow-insecure-no-auth]`, shutting both down cleanly on `Ctrl+C`/`SIGTERM`.

---

## Phase 5: Web UI Zip Installer (`dsot web install`) & Docker Foundation

**Modules:** `apps/cli/src/commands/web.rs`, `Dockerfile`, `docker-compose.yml`, `.dockerignore`

- `dsot web install [--file <LOCAL_ZIP> | --url <URL>] [--sha256 <HEX>] [--version <VER>]`:
  - Downloads zip (or reads local zip), verifies SHA-256 (mandatory when `--sha256` is given, or fetches sibling `.sha256` checksum from release URL).
  - Extracts via `zip` crate into `<data_dir>/web.tmp/` with strict **zip-slip protection** (reject any entry with `..` or absolute path!), verifies `index.html` exists, and atomically swaps into `<data_dir>/web/`.
- `static_web.rs`: if `web_dir` contains `index.html`, serves static files at `/` with SPA fallback to `index.html` for non-`/api/*` routes; if not installed, `/` returns a helpful JSON/HTML hint (`run dsot web install`).
- `Dockerfile` (multi-stage):
  - Stage 1: Rust builder compiling `dsot` release binary (`apps/cli`).
  - Stage 2: Minimal runtime (`debian:bookworm-slim` + `ca-certificates`), non-root `dsot` user, `VOLUME ["/data", "/music"]`, `EXPOSE 8080`, default `DSOT_DATA_DIR=/data`, `DSOT_HTTP_ENABLED=true`, `DSOT_HTTP_BIND=0.0.0.0:8080`, entrypoint `dsot serve`.
  - Clean `docker-compose.yml` example showing `/data`, `/music` (read-only mount), `DSOT_HTTP_PASSWORD`, and `DSOT_DISCOGS_TOKEN`.

---

## Verification Matrix

1. **Logging:** Unit test verifies `logging::init` writes formatted records to a temp log file and respects level filtering.
2. **`ConfigEditor`:** Updating nested fields, adding/removing local & S3 storages, and remapping paths preserves `# comments` and formatting, and rejects invalid patches without corrupting `config.toml`.
3. **Auth, Setup Mode & Bind Safety:**
   - Unauthenticated `GET /api/v1/artists` returns `401` (both in setup mode and after setup).
   - With no password configured, `GET /api/v1/health` reports `setup_required: true`; `POST /api/v1/auth/setup` creates the password (rejecting short passwords with `400`), sets `HttpOnly; SameSite=Strict` cookie, unlocks `/api/v1/*`, and a second `POST /api/v1/auth/setup` returns `409 Conflict`.
   - `POST /api/v1/auth/login` with wrong password returns `401`; right password sets `HttpOnly; SameSite=Strict` cookie and unlocks `/api/v1/*`; logout invalidates session.
   - Bearer token authenticates `/api/v1/*` and fails after revocation.
   - Binding `0.0.0.0:0` with `auth_required = false` fails cleanly before listening unless `--allow-insecure-no-auth` is passed.
4. **REST API E2E (`apps/cli/tests/cli_http_api.rs`):** Spins up the `axum` router against a temp `DsotStore` + mock `CatalogProvider`, exercising artists, search, catalog search/import, inbox lifecycle, storage status/scan, config read/patch, and SPA static fallback.
5. **Web Zip Installer:** Offline test installs a temp zip containing `index.html` + `assets/app.js` with SHA-256 verification, rejects bad SHA-256, and rejects a zip-slip (`../evil.txt`) archive!

---

## Proposed Task Breakdown (`work/tasks/m5/`)

Once this plan is approved, split into ~7 self-contained tasks under `work/tasks/m5/` with `index.md`:

1. `001-dual-logging-and-http-config.md` — `fern` console+file logging (`log.file`, `log.level`, quiet `iroh::protocol`) and `[http]` config section + env overrides.
2. `002-comment-preserving-config-editor.md` — `ConfigEditor` + `ConfigPatch` (`toml_edit` atomic validation + comment preservation) and refactor `remap_local_volume` onto it.
3. `003-http-auth-and-cli.md` — Argon2id password store (`http_auth.json`), opaque session cookies, BLAKE3-hashed Bearer tokens, bind safety guard, and `dsot http {set-password, token create/list/revoke}`.
4. `004-http-api-library-catalog-inbox.md` — `axum` router foundation, auth middleware, JSON error envelope, and `/api/v1/{health, auth, search, artists, release-groups, releases, recordings, tracks, catalog, inbox}` endpoints + tests.
5. `005-http-api-storage-files-devices-config.md` — `/api/v1/{storage, files, devices, sync, config}` endpoints + `dsot serve --http` integration + end-to-end API tests.
6. `006-web-zip-installer-and-static-serving.md` — `dsot web install` (SHA-256 verification, zip-slip guard, atomic swap) and SPA static file serving in `dsot serve` + offline tests.
7. `007-docker-packaging.md` — Multi-stage `Dockerfile`, `.dockerignore`, `docker-compose.yml`, and documentation in `README.md`.
