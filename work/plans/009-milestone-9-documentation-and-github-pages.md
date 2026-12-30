# Plan 009: Milestone 9 — Documentation Overhaul, `README.md` Rewrite, and `mdBook` GitHub Pages

- **Status:** Approved (implemented directly)
- **References:**
  - [README.md](../../README.md)
  - [ADR 007: Multi-Binary Architecture, HTTP REST API, and Auth](../../docs/adr/007-multi-binary-architecture-http-api-and-auth.md)
  - [docs/create-release.md](../../docs/create-release.md)

## Goal

Replace the outdated milestone roadmap in `README.md` with a crisp, user-first overview of DSOT (`v0.1.0+`), build a complete **plain-Markdown user documentation site powered by `mdBook`** published to GitHub Pages (`https://davidblkx.github.io/dsot/`), and keep technical/architecture docs (ADRs, C4, release guide) accessible at the bottom for curious readers without duplicating files.

### Definition of Done

1. **`README.md` overhaul:**
   - Removes the stale Milestone 1–4 Roadmap section.
   - Clearly presents DSOT's North Star, implemented features, downloads/install options (GitHub Releases, Docker, Docs site), concise quick-start examples (CLI, Server/Docker, Config), repository layout, and links to the full GitHub Pages documentation.
2. **`mdBook` site under `docs/` (`docs/book.toml`, `docs/SUMMARY.md`):**
   - Uses `src = "."` and `build-dir = "../target/book"` so every page is plain Markdown in `docs/` and existing files (`docs/adr/*`, `docs/architecture/*`, `docs/create-release.md`) are included directly with zero duplication.
   - Optional subtle `docs/theme/dsot.css` matching DSOT's design tokens (`docs/design/tokens.json`) for dark/light themes, plus built-in client-side search.
   - Covers every implemented feature, device setup, CLI command, configuration option, and HTTP API endpoint accurately (no planned-but-unimplemented features presented as shipping!).
3. **GitHub Pages Deployment (`.github/workflows/docs.yml`) + CI Link/Build Check:**
   - Builds the `mdBook` site and deploys to GitHub Pages (`https://davidblkx.github.io/dsot/`) on pushes to `main` (touching `docs/**` or `README.md`) and `workflow_dispatch`.
   - Validates `mdbook build` and internal relative Markdown links on PRs in `.github/workflows/docs.yml` (so broken links never merge).

### Explicit Non-Goals

- Documenting unimplemented features (e.g., audio playback, playlists, physical media grading, concert tracking) as already working — mention them only briefly in a "What's Next / Vision" note if helpful.
- Custom domain (`CNAME`) setup — uses the default `https://davidblkx.github.io/dsot/` for now.
- Heavy JS documentation frameworks (Docusaurus, VitePress, etc.) — pure `mdBook` + plain `.md`.

---

## Phase 1: `mdBook` Configuration & Information Architecture

**Files:** `docs/book.toml` *(new)*, `docs/SUMMARY.md` *(new)*, `docs/intro.md` *(new)*, `docs/theme/dsot.css` *(new)*

Proposed `docs/SUMMARY.md` structure (user documentation first, technical/architecture at the end):

```markdown
# Summary

[Introduction](./intro.md)
- [How DSOT Works](./guide/how-it-works.md)

# Setup by Device

- [Desktop App (Linux, macOS, Windows)](./devices/desktop.md)
- [Android & Android Auto](./devices/android.md)
- [Self-Hosted Server & Docker](./devices/server-and-docker.md)
- [CLI & Web Interface](./devices/cli-and-web.md)

# User Guides

- [Pairing & Syncing Devices](./guide/sync.md)
- [Storage Volumes & Cloud Backends (Local, USB, S3)](./guide/storage.md)
- [Importing, Organizing & Tagging Music](./guide/importing-and-organizing.md)
- [Catalog Providers & Inbox Triage](./guide/catalogs-and-inbox.md)

# Reference

- [CLI Command Reference](./reference/cli.md)
- [Configuration Reference (`config.toml` & Env Vars)](./reference/configuration.md)
- [HTTP API & Authentication](./reference/http-api.md)

# Architecture & Developers

- [Building from Source & Debug Builds](./dev/building.md)
- [Creating a Release](./create-release.md)
- [Architecture Overview (C4)](./architecture/README.md)
- [Architecture Decision Records](./adr/README.md)
  - [ADR 001: Single-SQLite Storage & Sync](./adr/001-sync-and-schema-evolution.md)
  - [ADR 002: Layered Resilient Configuration](./adr/002-configuration.md)
  - [ADR 003: Hybrid Runtime & Iroh Relays](./adr/003-runtime-and-node-topology.md)
  - [ADR 004: Digital Audio Files & Storage Backends](./adr/004-digital-files-and-storage-backends.md)
  - [ADR 005: Auto-Import, Organization & Tag Writing](./adr/005-local-file-import-organization-and-tagging.md)
  - [ADR 006: Multi-Provider Catalogs & External IDs](./adr/006-multi-provider-catalog-and-external-ids.md)
  - [ADR 007: Multi-Binary Architecture & HTTP Auth](./adr/007-multi-binary-architecture-http-api-and-auth.md)
```

- `docs/book.toml`:
  - `title = "DSOT Documentation"`, `src = "."`, `build-dir = "../target/book"`
  - `git-repository-url = "https://github.com/Davidblkx/dsot"`
  - `edit-url-template = "https://github.com/Davidblkx/dsot/edit/main/docs/{path}"`
  - `default-theme = "coal"` (or `"ayu"`), `preferred-dark-theme = "coal"`, `additional-css = ["theme/dsot.css"]`
  - Search enabled (`[output.html.search]`).

---

## Phase 2: User Documentation & Device Setup Guides

**Files:** `docs/intro.md`, `docs/guide/*.md`, `docs/devices/*.md`

- **`docs/intro.md` & `docs/guide/how-it-works.md`:** Plain-English explanation of DSOT: local-first library, 3-layer model (`Recording` vs `AudioAsset` vs `FileLocation`), why metadata syncs everywhere while audio files stay where you put them, and what is currently implemented vs planned next (clearly noting playback is coming next).
- **`docs/devices/desktop.md`:** Downloading Linux (`.deb`, `.AppImage`), macOS Apple Silicon (`.dmg`, including Gatekeeper note if unsigned), and Windows (`.msi`/`.exe`) from GitHub Releases; local in-process mode vs connecting to a remote DSOT server; lock note when running alongside `dsot serve`.
- **`docs/devices/android.md`:** Installing the signed APK (`dsot-vX.Y.Z-android.apk`), Samsung Z Fold / tablet adaptive two-pane layout, importing music folders on Android scoped storage, pairing with desktop/server, and **Android Auto** setup & Desktop Head Unit (DHU) testing.
- **`docs/devices/server-and-docker.md`:** Running with `docker compose` (`ghcr.io/davidblkx/dsot`), persistent `/data` and read-only `/music` mounts, adding `/music` via Settings → Storage, first-run Web UI password setup vs `DSOT_HTTP_PASSWORD`, reverse proxy + HTTPS (`http.secure_cookies = true`), and non-loopback bind safety.
- **`docs/devices/cli-and-web.md`:** Installing the `dsot` binary, `dsot init`, `dsot web install`, `dsot serve --http`, and managing HTTP passwords & Bearer API tokens.
- **`docs/guide/sync.md`, `storage.md`, `importing-and-organizing.md`, `catalogs-and-inbox.md`:** Clear task-oriented guides with real copy-pasteable examples covering Iroh pairing, relays, removable USB drives + `dsot storage remap`, S3 buckets + `no_metadata`, `dsot file import` / `organize` / `write-tags`, Deezer/MusicBrainz/Discogs setup (including Discogs token), and Inbox resolution.

---

## Phase 3: Reference Docs & `README.md` Overhaul

**Files:** `docs/reference/cli.md`, `docs/reference/configuration.md`, `docs/reference/http-api.md`, `docs/dev/building.md`, `README.md`

- **`docs/reference/cli.md`:** Complete, verified reference of every `dsot` subcommand (`init`, `info`, `config`, `artist`, `release-group`, `release`, `recording`, `track`, `inbox`, `search`, `catalog`, `mb`, `file`, `storage`, `device`, `sync`, `serve`, `http`, `web`) and global flags (`--config`, `--data-dir`, `--json`), cross-checked directly against `apps/cli/src/main.rs` and `dsot --help`!
- **`docs/reference/configuration.md`:** Complete reference of every `config.toml` section (`device`, `log`, `network`, `musicbrainz`, `catalog`, `storage`, `http`), default values, layout template variables (`{artist}`, `{album_artist}`, `{year}`, `{album}`, `{disc_prefix}`, `{track}`, `{title}`, `{ext}`), and every `DSOT_*` environment variable, cross-checked directly against `crates/core/src/config/`!
- **`docs/reference/http-api.md`:** Auth model (first-run setup, Argon2id, `dsot_session` cookie, Bearer tokens, device-local `http_auth.json`), error envelope, and grouped `/api/v1/*` endpoint table.
- **`docs/dev/building.md`:** Consolidates developer build prerequisites (Rust, Node 22, Tauri, Android SDK/NDK, `nu scripts/build-debug.nu`, `docs/design/tokens.json`) moved out of `README.md` so `README.md` stays user-focused.
- **`README.md`:** Rewritten cleanly:
  - Concise intro + badges/links (Docs site `https://davidblkx.github.io/dsot/`, Latest Release, Docker GHCR)
  - Feature highlights (what works today, no stale Milestone 1–4 roadmap!)
  - Quick Start (Desktop, Android, Docker, CLI)
  - Configuration & CLI highlights (pointing to the full reference pages)
  - Repository structure & developer/release doc links

---

## Phase 4: GitHub Pages Deployment Workflow (`.github/workflows/docs.yml`)

**File:** `.github/workflows/docs.yml` *(new)*

- Triggers:
  - `push` to `main` (paths: `docs/**`, `README.md`, `.github/workflows/docs.yml`)
  - `pull_request` (same paths — builds & checks links without deploying!)
  - `workflow_dispatch`
- `permissions: { contents: read, pages: write, id-token: write }`, `concurrency: { group: pages, cancel-in-progress: false }`.
- Job `build`: downloads `mdbook` release binary (pinned version, fast & zero compile time!), runs `mdbook build docs`, runs a quick internal Markdown link check, and uploads `target/book` via `actions/upload-pages-artifact@v3`.
- Job `deploy` (`if: github.event_name != 'pull_request' && github.ref == 'refs/heads/main'`): deploys via `actions/deploy-pages@v4` with `environment: github-pages`.

*(One-time GitHub repo setting reminder: under **Settings → Pages → Build and deployment → Source**, select **GitHub Actions**.)*

---

## Verification Matrix

1. **Accurate Reference Cross-Check:** Every documented CLI command and config key verified against `apps/cli/src/` and `crates/core/src/config/`.
2. **`mdBook` Build Check:** `mdbook build docs` (if `mdbook` is installed locally; or install/verify) succeeds with zero errors and generates `target/book/index.html`.
3. **Link Verification:** Python script verifies 100% of relative Markdown links across `README.md` and `docs/**/*.md` resolve cleanly (0 broken links).
4. **Rust Workspace Unbroken:** `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` still pass.

---

## Proposed Task Breakdown (`work/tasks/m9/` — After Plan Approval)

1. `001-mdbook-setup-and-pages-workflow.md` — `docs/book.toml`, `docs/SUMMARY.md`, `docs/theme/dsot.css`, `docs/intro.md`, `docs/dev/building.md`, and `.github/workflows/docs.yml`.
2. `002-user-guides-and-device-setup.md` — `docs/guide/*.md` (how it works, sync, storage, importing/organizing, catalogs/inbox) and `docs/devices/*.md` (desktop, android + Android Auto, server/Docker, CLI/Web).
3. `003-reference-docs-and-readme-overhaul.md` — `docs/reference/{cli,configuration,http-api}.md` (cross-checked against source code) and full `README.md` rewrite (removing outdated roadmap) + full link & `mdbook build` verification.
