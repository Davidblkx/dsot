# Task 006: Web UI Zip Installer (`dsot web install`) & Static SPA Serving

- **Milestone Index:** [work/tasks/m5/index.md](./index.md)
- **Parent Plan:** [Plan 005: Milestone 5](../../plans/005-milestone-5-server-api-and-foundations.md)
- **Depends On:** [Task 005](./005-http-api-storage-files-devices-config.md)

---

## Objective

Implement `dsot web install` to safely download (or install from a local zip), verify SHA-256, guard against zip-slip path traversal, and atomically extract static Web UI assets into `<data_dir>/web/`, and wire SPA static file serving (with `index.html` fallback) into `dsot serve --http`.

---

## Files & Modules in Scope

- `Cargo.toml` — Add `zip = { version = "2", default-features = false, features = ["deflate"] }` (or latest 2.x) to `[workspace.dependencies]`.
- `apps/cli/Cargo.toml` — Add `zip`, `reqwest`, `sha2`, `data-encoding` (from workspace) to `apps/cli` (keep `crates/core` free of `zip`!).
- `apps/cli/src/commands/web.rs` *(new)* — `dsot web install [--file <PATH> | --url <URL>] [--sha256 <HEX>] [--version <VER>]` and `dsot web status`.
- `apps/cli/src/commands/mod.rs` & `apps/cli/src/main.rs` — Wire `Command::Web(web::WebCommand)`.
- `apps/cli/src/http/static_web.rs` *(new)* — Static asset handler + SPA fallback (`index.html`) for non-`/api/*` routes, plus helpful fallback page/JSON when no Web UI bundle is installed yet.
- `apps/cli/src/http/mod.rs` — Attach `static_web` fallback to the `axum` router (ensuring static assets are **public** so the login/setup screen renders!).

### Explicit Non-Goals

- Do **not** build the Svelte frontend itself (that is Milestone 6).
- Do **not** allow `/api/*` misses to fall back to `index.html`—unknown `/api/*` routes MUST return `404` JSON error envelope!

---

## Detailed Requirements

### 1. Safe Zip Installer (`apps/cli/src/commands/web.rs`)

- **Sources:**
  - `--file <PATH>`: read local `.zip` file directly (great for offline installs and tests!).
  - `--url <URL>`: download `.zip` via `reqwest`.
  - Neither given: resolve URL from `config.http.web_release_url` or default GitHub release URL `https://github.com/Davidblkx/dsot/releases/download/v<version>/dsot-web-v<version>.zip` (using `--version` or `env!("CARGO_PKG_VERSION")`).
- **SHA-256 verification:**
  - Compute SHA-256 hex digest of the zip bytes.
  - If `--sha256 <HEX>` is provided, compare case-insensitively and fail before extracting on mismatch.
  - If downloading from a URL without `--sha256`, attempt to fetch `<url>.sha256` (first hex token) unless `--no-verify` is explicitly passed; fail on mismatch!
- **Zip-slip protection & atomic swap:**
  1. Extract into a fresh staging directory `<web_dir>.tmp.<uuid>`.
  2. For every entry in the zip, call `entry.enclosed_name()` (or manually reject any `Component::ParentDir`, `Component::RootDir`, `Component::Prefix`, and symlinks). If *any* entry is unsafe, delete the staging dir and return an error!
  3. Verify `index.html` exists at the root of the staging directory (if the zip wraps everything in a single top-level directory containing `index.html`, either require root `index.html` or cleanly unwrap—document clearly and test!).
  4. Atomically swap staging dir into `web_dir` (backup old `web_dir` to `.old.<uuid>`, rename staging → `web_dir`, remove `.old.<uuid>`).
- `dsot web status`: prints whether `web_dir` exists, contains `index.html`, and its resolved path (supports `--json`).

### 2. Static Web UI Serving (`apps/cli/src/http/static_web.rs`)

- Mounted as fallback for non-`/api/*` routes (no auth required so the Svelte login/setup UI loads!).
- **Path safety:** Reject any request path containing `..` or escaping `web_dir`.
- **Resolution:**
  - If `web_dir/index.html` does not exist: return `200 OK` (or `503`? `200 OK` HTML with a clean message: *"DSOT HTTP API is running. Web UI is not installed — run `dsot web install`."* so visiting `http://localhost:8080/` in a browser is friendly and clear).
  - If the requested path maps to an existing file inside `web_dir`: serve it with appropriate `Content-Type` (`text/html`, `text/javascript`, `text/css`, `image/svg+xml`, `image/png`, `application/json`, `font/woff2`, etc.).
  - Otherwise (client-side SPA routes like `/artists/123` or `/settings`): serve `web_dir/index.html` with `200 OK`.
  - Requests starting with `/api/` that do not match a registered route MUST still return `404 Not Found` with the JSON error envelope (never `index.html`!).

---

## Acceptance Criteria

- [ ] Offline test creates a temp zip with `index.html` + `assets/app.js`, installs it with `dsot web install --file ... --sha256 <valid>`, and verifies extraction into `web_dir`.
- [ ] Mismatched `--sha256` fails before extracting and leaves `web_dir` untouched.
- [ ] A malicious zip containing `../evil.txt` is rejected cleanly with zero files written outside `web_dir`.
- [ ] HTTP tests verify: `GET /` serves `index.html`, `GET /assets/app.js` serves JS with `text/javascript`, `GET /artists/123` falls back to `index.html`, and `GET /api/v1/does-not-exist` returns `404` JSON (not `index.html`).
- [ ] When `web_dir` is empty/missing, `GET /` returns the friendly "run `dsot web install`" hint.

---

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```
