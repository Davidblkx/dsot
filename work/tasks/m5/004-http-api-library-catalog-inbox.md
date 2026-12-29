# Task 004: HTTP REST API Foundation & Library / Catalog / Inbox Routes

- **Milestone Index:** [work/tasks/m5/index.md](./index.md)
- **Parent Plan:** [Plan 005: Milestone 5](../../plans/005-milestone-5-server-api-and-foundations.md)
- **Depends On:** [Task 003](./003-http-auth-and-cli.md)

---

## Objective

Build the `axum` HTTP router foundation, authentication middleware, JSON error envelope, and `/api/v1/*` routes for **health, auth/setup/tokens, FTS5 search, library CRUD (artists, release groups, releases, recordings, tracks), catalog providers (search/import), and inbox**.

---

## Files & Modules in Scope

- `Cargo.toml` — Add `axum = "0.8"` and `tower = "0.5"` (and `tower-http = { version = "0.6", features = ["trace", "fs"] }` if needed) to `[workspace.dependencies]`.
- `apps/cli/Cargo.toml` — Add `axum`, `tower`, `tower-http` to `apps/cli` (keep `crates/core` completely free of HTTP server deps!).
- `apps/cli/src/http/mod.rs` — `AppState`, `build_router(state: AppState) -> Router`, auth middleware layer.
- `apps/cli/src/http/error.rs` *(new)* — `ApiError` implementing `IntoResponse` with `{ "error": { "code": "...", "message": "..." } }`, mapping `DsotError` and `AuthError` cleanly to HTTP status codes (`400`, `401`, `404`, `409`, `422`, `500`).
- `apps/cli/src/http/auth_routes.rs` *(new)* — `GET /api/v1/health`, `POST /api/v1/auth/setup`, `POST /api/v1/auth/login`, `POST /api/v1/auth/logout`, `GET /api/v1/auth/me`, `GET/POST /api/v1/auth/tokens`, `DELETE /api/v1/auth/tokens/{id}`.
- `apps/cli/src/http/library.rs` *(new)* — Search & library CRUD routes (split into `library.rs` + `library_items.rs` if approaching 300 prod lines!).
- `apps/cli/src/http/catalog.rs` *(new)* — `/api/v1/catalog/{providers, search, import}`.
- `apps/cli/src/http/inbox.rs` *(new)* — `/api/v1/inbox` lifecycle routes.

### Explicit Non-Goals

- Do **not** implement `/api/v1/{storage, files, devices, sync, config}` or `dsot serve --http` wiring yet (Task 005).
- Do **not** implement `dsot web install` or static SPA serving yet (Task 006).
- Do **not** write any SQL inside HTTP handlers—call `dsot_core` services via `SharedStore::with_async`.

---

## Detailed Requirements

### 1. `AppState` & Auth Middleware (`apps/cli/src/http/mod.rs`)

- `AppState` holds:
  - `store: SharedStore`
  - `config: Arc<RwLock<DsotConfig>>`
  - `config_path: Option<PathBuf>`
  - `auth: Arc<AuthState>`
  - `auth_required: bool`
  - `secure_cookies: bool`
  - `node: Option<Arc<DsotNode>>` (optional so unit tests can construct `AppState` without starting Iroh!)
  - `catalog_chain: Arc<ProviderChain>` (injectable for offline mock-provider tests!)
- **Auth middleware:**
  - Checks `Authorization: Bearer <token>` first, then `Cookie: dsot_session=<token>`.
  - Public API routes: `GET /api/v1/health`, `POST /api/v1/auth/setup`, `POST /api/v1/auth/login`.
  - All other `/api/v1/*` routes return `401 Unauthorized` unless authenticated (or `!state.auth_required`).
  - Session cookies set by `/api/v1/auth/setup` and `/api/v1/auth/login`:
    `dsot_session=<token>; HttpOnly; SameSite=Strict; Path=/; Max-Age=604800` (append `; Secure` when `state.secure_cookies` is `true`).
  - `POST /api/v1/auth/logout` revokes the cookie session and returns `Set-Cookie: dsot_session=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0`.

### 2. Health & Auth Endpoints (`auth_routes.rs`)

- `GET /api/v1/health` → `{ "status": "ok", "cli_version": "...", "core_version": "...", "device_name": "...", "auth_required": bool, "setup_required": bool, "authenticated": bool }`
- `POST /api/v1/auth/setup` (`{ "password": "..." }`) → calls `auth.setup_password`, sets session cookie, returns `200 { "authenticated": true }`. Returns `400` on weak password, `409` if already configured.
- `POST /api/v1/auth/login` (`{ "password": "..." }`) → verifies password, sets session cookie, returns `200 { "authenticated": true }` or `401`.
- `POST /api/v1/auth/logout` → revokes session, clears cookie, returns `200 { "authenticated": false }`.
- `GET /api/v1/auth/me` → `200 { "authenticated": true, "auth_required": bool }`.
- `GET /api/v1/auth/tokens` → list of token summaries (no hashes!).
- `POST /api/v1/auth/tokens` (`{ "name": "..." }`) → `201 { "id", "name", "token", "created_at_ms" }`.
- `DELETE /api/v1/auth/tokens/{id}` → `200 { "revoked": true }` or `404`.

### 3. Library, Search, Catalog & Inbox Routes

- **Search:** `GET /api/v1/search?q=...` → calls `LibraryService::search`.
- **Artists:** `GET /api/v1/artists`, `POST /api/v1/artists`, `GET /api/v1/artists/{id}`, `PATCH /api/v1/artists/{id}`, `DELETE /api/v1/artists/{id}`, `POST /api/v1/artists/{id}/aliases`.
- **Release Groups:** `GET /api/v1/release-groups`, `POST /api/v1/release-groups`, `GET /api/v1/release-groups/{id}`, `DELETE /api/v1/release-groups/{id}`.
- **Releases:** `GET /api/v1/releases`, `POST /api/v1/releases`, `GET /api/v1/releases/{id}`, `DELETE /api/v1/releases/{id}`.
- **Recordings:** `GET /api/v1/recordings`, `POST /api/v1/recordings`, `GET /api/v1/recordings/{id}`, `DELETE /api/v1/recordings/{id}`.
- **Tracks:** `GET /api/v1/tracks`, `POST /api/v1/tracks`, `DELETE /api/v1/tracks/{id}`.
- **Catalog:**
  - `GET /api/v1/catalog/providers` → configured provider names and enabled status.
  - `GET /api/v1/catalog/search?q=...&artist=...&provider=...&limit=...` → searches via `ProviderChain` (or named provider).
  - `POST /api/v1/catalog/import` (`{ "release_ref": "deezer:302127" }`) → fetches release and persists via `save_catalog_release`.
- **Inbox:**
  - `GET /api/v1/inbox` (optional `?status=pending|resolved|failed`), `POST /api/v1/inbox`
  - `POST /api/v1/inbox/{id}/resolve`, `POST /api/v1/inbox/{id}/fail`, `POST /api/v1/inbox/{id}/reopen`, `DELETE /api/v1/inbox/{id}`

---

## Acceptance Criteria

- [ ] `crates/core/Cargo.toml` has zero HTTP server dependencies (`axum`/`tower`).
- [ ] Unauthenticated requests to `/api/v1/artists` return `401` with JSON error envelope.
- [ ] First-run flow works end-to-end: `GET /api/v1/health` (`setup_required: true`) → `POST /api/v1/auth/setup` (sets `HttpOnly; SameSite=Strict` cookie) → second `POST /api/v1/auth/setup` returns `409` → authenticated requests succeed → `POST /api/v1/auth/logout` invalidates cookie.
- [ ] Bearer API tokens created via `POST /api/v1/auth/tokens` authenticate requests and fail with `401` after `DELETE /api/v1/auth/tokens/{id}`.
- [ ] Library CRUD, FTS5 search, catalog search/import (with offline mock provider), and inbox lifecycle routes all pass automated router tests.
- [ ] Every source file stays ≤ 300 prod lines (≤ 500 total) and passes clippy with `-D warnings`.

---

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```
