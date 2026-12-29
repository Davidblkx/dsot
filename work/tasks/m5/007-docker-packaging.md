# Task 007: Multi-Stage Docker Packaging & Server Documentation

- **Milestone Index:** [work/tasks/m5/index.md](./index.md)
- **Parent Plan:** [Plan 005: Milestone 5](../../plans/005-milestone-5-server-api-and-foundations.md)
- **Depends On:** [Task 006](./006-web-zip-installer-and-static-serving.md)

---

## Objective

Create a production-ready multi-stage `Dockerfile`, `.dockerignore`, and `docker-compose.yml` bundling `dsot serve --http` (with optional web bundle copy hook ready for Milestone 6), and document the HTTP server, first-run password setup, `dsot web install`, and Docker usage in `README.md`.

---

## Files & Modules in Scope

- `Dockerfile` *(new)* — Multi-stage Rust build → minimal non-root `debian:bookworm-slim` runtime.
- `.dockerignore` *(new)* — Exclude `target/`, `.git/`, `work/`, local temp/data dirs from Docker build context.
- `docker-compose.yml` *(new)* — Clean self-hosted compose example with `/data`, `/music` (read-only), port `8080`, `DSOT_HTTP_PASSWORD` (optional—omit to use Web UI first-run setup!), and `DSOT_DISCOGS_TOKEN`.
- `README.md` — Add a concise "Server, HTTP API & Docker" section documenting `dsot serve --http`, first-run Web UI password setup vs `DSOT_HTTP_PASSWORD`, `dsot http token`, `dsot web install`, and `docker compose up`.

### Explicit Non-Goals

- Do **not** push Docker images to any registry or add CI/CD release workflows yet.
- Do **not** document Milestone 6 (`apps/web`, `apps/desktop`) or Milestone 7 (`apps/android`) as already implemented.

---

## Detailed Requirements

### 1. `Dockerfile`

- **Stage 1 (`builder`):** `rust:1-bookworm` (or matching Rust toolchain supporting edition 2024—check `rustc --version` in workspace and pin e.g. `rust:1.88-bookworm` or `rust:latest` with a clear comment).
  - Builds `cargo build --release -p dsot-cli` (`target/release/dsot`).
- **Stage 2 (`runtime`):** `debian:bookworm-slim`
  - Installs `ca-certificates` (for HTTPS requests to Deezer/MusicBrainz/Discogs/S3 and Iroh relays) and `curl` (or uses `dsot` / minimal healthcheck).
  - Creates a non-root user (`dsot`, UID 1000) owning `/data`, `/music`, and `/opt/dsot/web`.
  - Copies `/usr/local/bin/dsot` from builder.
  - Sets sane defaults:
    - `DSOT_DATA_DIR=/data`
    - `DSOT_HTTP_ENABLED=true`
    - `DSOT_HTTP_BIND=0.0.0.0:8080`
    - `DSOT_HTTP_WEB_DIR=/opt/dsot/web`
  - `VOLUME ["/data", "/music"]`
  - `EXPOSE 8080`
  - `ENTRYPOINT ["dsot"]`
  - `CMD ["serve"]`
  - `HEALTHCHECK` checking `http://127.0.0.1:8080/api/v1/health`.

### 2. `docker-compose.yml` & `.dockerignore`

- `docker-compose.yml`:
  - Builds `.`
  - Maps `8080:8080`
  - Mounts `./data:/data` and `${MUSIC_DIR:-./music}:/music:ro`
  - Shows optional `DSOT_HTTP_PASSWORD` (with comment explaining that omitting it enables first-run password setup in the Web UI!) and optional `DSOT_DISCOGS_TOKEN`.
  - Sets `restart: unless-stopped`.
- `.dockerignore`: excludes `target`, `.git`, `work`, `docs`, `*.db`, `*.db-wal`, `*.db-shm`, `INIT.md`, `.env`.

### 3. `README.md` Updates

- Document:
  - Starting the server: `dsot serve --http`
  - Auth & First-Run Setup: Web UI first-run password setup, `dsot http set-password`, `dsot http token create/list/revoke`, `DSOT_HTTP_PASSWORD`, and the non-loopback bind safety rule.
  - Installing the Web UI bundle: `dsot web install`
  - Running with Docker: `docker compose up -d`

---

## Acceptance Criteria

- [ ] `Dockerfile`, `.dockerignore`, and `docker-compose.yml` exist at repo root and are syntactically valid.
- [ ] If `docker` is installed on the machine, `docker build -t dsot:local .` succeeds (if `docker` is not available in the test environment, note it in the Deviations Log and verify `cargo build --release -p dsot-cli` + `Dockerfile` lint/syntax).
- [ ] `README.md` accurately documents only implemented Milestone 1–5 features.
- [ ] `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` pass cleanly.

---

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
# Optional if Docker daemon is available:
docker build -t dsot:local .
```
