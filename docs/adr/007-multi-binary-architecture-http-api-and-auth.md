# ADR 007: Multi-Binary Architecture (CLI/HTTP Server, Svelte Web, Tauri Desktop, Android/UniFFI, and Docker)

- **Status:** Accepted
- **Date:** 2026-12-29

## Context

With Milestones 1–4 complete, `dsot-core` delivers single-SQLite Cell-Level LWW sync, Iroh peer pairing and `iroh-blobs` transfer, storage volumes with health/priority resolution, S3 cloud storage, offline audio scanning, automatic multi-provider album importing (Deezer, MusicBrainz, Discogs), structured organization, and opt-in `lofty` tag writing.

Before adding audio playback, we need to establish the foundations for every client binary in DSOT's North Star:
- **CLI + Server (`apps/cli`):** Power-user CLI and self-hosted HTTP REST API + static Web UI server (`dsot serve`).
- **Web (`apps/web`):** Static client-side SPA talking to the HTTP REST API, distributed as a versioned zip (`dsot web install`) and bundled in Docker.
- **Desktop (`apps/desktop`):** Cross-platform desktop app (macOS, Windows, Linux) sharing the Web UI without duplicating frontend code.
- **Android (`apps/android`):** Native mobile app supporting **Android Auto** (`MediaLibraryService`) and **foldable devices** (e.g., Samsung Z Fold cover screen ↔ unfolded tablet adaptive layouts).
- **Docker:** Ready-to-run self-hosted container bundling `dsot serve` + `apps/web`.

Every frontend must support the same initial feature set (adding/importing metadata, managing storage sources & scanning folders, search, inbox, device sync, and editing `config.toml`), with coherent styling tailored to each form factor.

## Decision

### 1. Multi-Binary Workspace Layout & Technology Choices

- **`crates/core` (`dsot-core`):** Remains strictly UI-agnostic and free of HTTP server crates (`axum`/`tower`) so mobile/FFI builds stay lean.
- **`apps/cli` (`dsot-cli`, binary `dsot`):** Continues as both the local CLI and the server (`dsot serve`). Hosts the optional `axum` HTTP REST API (`/api/v1/*`), static web asset serving, and `dsot web install`.
- **`apps/web` (TypeScript + Svelte + Vite):** Static SPA compiled to `dist/`. Talks to a thin `DsotClient` TypeScript interface with two adapters:
  - `HttpDsotClient` (for browser, Docker, and remote `dsot serve` instances).
  - `TauriDsotClient` (for in-process desktop commands).
- **`apps/desktop` (Tauri v2):** Wraps `apps/web` with direct in-process `dsot-core` Rust commands (no separate background daemon required on desktop, native OS folder pickers, optional system tray, macOS/Windows/Linux builds). Can optionally point at a remote `dsot serve` URL.
- **`crates/ffi` + `apps/android` (UniFFI + Kotlin + Jetpack Compose):** Native Android app calling `dsot-core` directly in-process via UniFFI (full offline SQLite + Iroh P2P on device). Uses Jetpack Compose Adaptive (`WindowSizeClass`, `ListDetailPaneScaffold`, `NavigationSuiteScaffold`) for Samsung Z Fold cover/unfolded layouts and native Media3 `MediaLibraryService` for Android Auto.
- **Shared design tokens (`docs/design/tokens.json`):** Single source of truth for palette, typography, spacing, and radii consumed by CSS variables in `apps/web` (Web + Desktop) and Compose `MaterialTheme` in `apps/android`.

### 2. HTTP REST API (`/api/v1/*`) & Single-Owner Authentication Model

Configured under `[http]` in `config.toml`:
- `http.enabled: bool` (default `false`; enabled via config or `dsot serve --http`).
- `http.bind: String` (default `"127.0.0.1:8080"`).
- `http.auth_required: bool` (default `true`; may be set `false` **only** when bound to loopback `127.0.0.1` / `::1`—`dsot serve` refuses to bind non-loopback addresses like `0.0.0.0` without authentication unless explicitly forced with `--allow-insecure-no-auth`).
- `http.web_dir: Option<PathBuf>` (defaults to `<data_dir>/web`).
- **Authentication (strictly device-local, never in SQLite):**
  - Passwords, API token hashes, and sessions are **never stored in `dsot.db` (SQLite)** and never enter `sync_cells`.
  - Single-owner password hashed with **Argon2id** and stored exclusively in a local `<data_dir>/http_auth.json` file (mode `0600` on Unix), managed via first-run Web UI setup (`POST /api/v1/auth/setup`), `dsot http set-password`, or `DSOT_HTTP_PASSWORD` (for headless Docker bootstrap).
  - **First-run Setup Mode:** When `auth_required == true` and no password or API tokens exist yet, `dsot serve --http` starts in setup mode: all `/api/v1/*` data endpoints remain locked (`401`), `GET /api/v1/health` reports `setup_required: true`, and the Web UI presents a one-time "Create Password" screen calling `POST /api/v1/auth/setup`. Once a password is set, `POST /api/v1/auth/setup` permanently returns `409 Conflict` and immediately issues a logged-in session cookie.
  - **Web UI sessions:** `POST /api/v1/auth/login` verifies password and sets a random 256-bit opaque session token in an `HttpOnly; SameSite=Strict` cookie (`Secure` when behind HTTPS/configured), tracked in-memory only. `POST /api/v1/auth/logout` revokes it.
  - **API tokens:** `dsot http token create/list/revoke` (and `/api/v1/auth/tokens`) manages opaque Bearer tokens stored exclusively as BLAKE3 hashes in `<data_dir>/http_auth.json` (never in SQLite) for scripts and automation (`Authorization: Bearer <token>`).

### 3. Web UI Distribution & Docker Packaging

- **Downloadable zip:** Releases publish `dsot-web-v<version>.zip` + SHA-256 checksum. `dsot web install [--url <URL>] [--sha256 <HEX>] [--version <VER>]` downloads, verifies SHA-256, and atomically extracts into `<data_dir>/web/` (with safe zip-slip path validation).
- **Docker:** Multi-stage `Dockerfile` builds the `dsot` binary and bundles static web assets into `/opt/dsot/web`, running `dsot serve --http` bound to `0.0.0.0:8080` with `/data` (SQLite, `device.key`, `http_auth.json`, blob cache) and `/music` volume mounts.

### 4. Dual Logging (Console + File)

Wire the existing `log.level` and `log.file: Option<PathBuf>` config fields using `fern` (over our existing `log` macros) so every binary (`dsot` CLI, `dsot serve`, Docker, and Tauri Desktop) can log simultaneously to console (stderr) and an append-mode log file, while keeping `iroh::protocol=error` quiet by default unless `Debug`/`Trace`.

### 5. Comment-Preserving Configuration Editing (`ConfigEditor`)

Generalize Milestone 2's `toml_edit` remapper into `crates/core/src/config/edit.rs` so the Web UI, Desktop UI, and HTTP API can read redacted `DsotConfig` + `ConfigWarning`s and patch individual keys in `config.toml` atomically without destroying hand-written comments or formatting.

### 6. Phased Sequencing

Deliver across three focused milestones:
- **Milestone 5:** Logging (console + file), `ConfigEditor`, HTTP REST API (`/api/v1/*`) + Auth, `dsot web install`, and Docker foundation.
- **Milestone 6:** `apps/web` (TypeScript + Svelte + Vite + shared design tokens) and `apps/desktop` (Tauri v2 wrapping `apps/web` + in-process `dsot-core`).
- **Milestone 7:** `crates/ffi` (UniFFI) and `apps/android` (Kotlin + Jetpack Compose adaptive Z Fold UI + Android Auto `MediaLibraryService` foundation).

## Consequences

### Positive
- One shared Svelte UI powers Web, Docker, and macOS/Windows/Linux Desktop via Tauri v2, avoiding the multi-platform GUI duplication pain from `main`.
- Native Kotlin + Compose + UniFFI gives first-class Android Auto and Samsung Z Fold support while keeping 100% of business logic in `dsot-core`.
- Single-owner Argon2id + cookie + Bearer auth is simple, auditable, and safe by default when exposed on a LAN or Docker host.
- `dsot-core` stays completely free of HTTP server and GUI dependencies.

### Negative / Trade-offs
- Introduces a TypeScript/Node toolchain for `apps/web` & `apps/desktop` and a Gradle/Kotlin toolchain for `apps/android` (each cleanly isolated under `apps/` so `cargo test --workspace` remains fast and pure Rust).
- Running `dsot serve --http` requires the web bundle to be installed (`dsot web install` or bundled in Docker) to serve `/`; API endpoints `/api/v1/*` always work regardless.
