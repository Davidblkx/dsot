# Task 005: HTTP API Storage / Files / Devices / Config Routes & `dsot serve --http`

- **Milestone Index:** [work/tasks/m5/index.md](./index.md)
- **Parent Plan:** [Plan 005: Milestone 5](../../plans/005-milestone-5-server-api-and-foundations.md)
- **Depends On:** [Task 002](./002-comment-preserving-config-editor.md), [Task 004](./004-http-api-library-catalog-inbox.md)

---

## Objective

Complete the `/api/v1/*` REST API with **storage, files, devices/sync, and config read/patch** routes, wire the HTTP server into `dsot serve [--http] [--bind <ADDR>] [--allow-insecure-no-auth]` alongside Iroh with clean shared shutdown, and add end-to-end HTTP API integration tests.

---

## Files & Modules in Scope

- `apps/cli/src/http/storage_files.rs` *(new)* — `/api/v1/storage/*` and `/api/v1/files/*` routes (split into `storage.rs` + `files.rs` if approaching 300 prod lines).
- `apps/cli/src/http/devices.rs` *(new)* — `/api/v1/devices/*` and `/api/v1/sync` routes.
- `apps/cli/src/http/config_routes.rs` *(new)* — `GET /api/v1/config` and `PATCH /api/v1/config` (using `ConfigEditor`).
- `apps/cli/src/http/mod.rs` — Mount new route groups and expose `serve_http(listener, router, shutdown_rx)`.
- `apps/cli/src/commands/serve.rs` — Add `--http`, `--bind <ADDR>`, and `--allow-insecure-no-auth` flags; start HTTP server concurrently with `DsotNode` when `--http` or `config.http.enabled` is true; shut down both cleanly on `Ctrl+C`/`SIGTERM`.
- `apps/cli/tests/cli_http_api.rs` *(new)* — End-to-end integration tests exercising the HTTP server on a real ephemeral `127.0.0.1:0` socket.

### Explicit Non-Goals

- Do **not** implement `dsot web install` or static SPA asset serving yet (Task 006).
- Do **not** implement audio streaming endpoints (deferred to Playback milestone).

---

## Detailed Requirements

### 1. Storage & File Routes (`storage_files.rs`)

- `GET /api/v1/storage/status` — Lists configured volumes (`default`, `[storage.local.*]`, `[storage.s3.*]`) with their `StorageHealth`, `mode`, `priority`, and file counts.
- `POST /api/v1/storage/scan` (`{ "volumes": Option<Vec<String>>, "force_prune": bool }`) — Runs `LocalStorage::scan_volume` (via `spawn_blocking` / async) and returns scan summary.
- `POST /api/v1/storage/organize` (`{ "volume": String, "dry_run": bool, "write_tags": bool }`) — Runs `organize_volume` and returns organize report.
- `GET /api/v1/files` (optional `?volume=...&recording_id=...`) — Lists indexed `AudioFile` records.
- `GET /api/v1/files/{id}` — Returns file details + locations.
- `POST /api/v1/files/import` (`{ "path": PathBuf, "volume": Option<String>, "provider": Option<String>, "release_id": Option<String>, "dry_run": bool, "write_tags": bool }`) — Runs `import_directory` using the server's `ProviderChain`.
- `POST /api/v1/files/{id}/pin` / `DELETE /api/v1/files/{id}/pin` — Pins/unpins in `BlobCache`.
- `GET /api/v1/files/cache` / `POST /api/v1/files/cache/prune` — Cache stats and eviction.

### 2. Devices & Sync Routes (`devices.rs`)

- `GET /api/v1/devices` — Returns local device info (`name`, `endpoint_id`, `addresses` when `node` is running) + paired devices list from `DsotStore`.
- `POST /api/v1/devices/invite` — Generates a one-time `PairingTicket` via `DsotNode::invite()` (returns `503` if node is not running).
- `POST /api/v1/devices/pair` (`{ "ticket": "dsot1..." }`) — Pairs with remote device via `DsotNode::pair()`.
- `DELETE /api/v1/devices/{id}` — Unpairs device.
- `POST /api/v1/sync` (`{ "target": Option<String> }`) — Triggers on-demand sync with one paired device or all paired devices via `DsotNode` and returns sync stats.

### 3. Config Routes (`config_routes.rs`)

- `GET /api/v1/config` — Returns `{ "config": <redacted DsotConfig>, "warnings": [...], "config_path": Option<PathBuf> }`. All `Secret` fields are automatically redacted by `Secret`'s `Serialize` impl.
- `PATCH /api/v1/config` (body: `ConfigPatch`) — Calls `ConfigEditor::apply(...)`, updates the in-memory `Arc<RwLock<DsotConfig>>`, and returns `{ "config": ..., "warnings": [...], "restart_required": bool }` (e.g., `restart_required: true` when `http.bind` or `network.*` changed). Returns `400` if `ConfigEditor` rejects invalid values.

### 4. `dsot serve` Integration (`apps/cli/src/commands/serve.rs`)

- Add flags to `ServeArgs`:
  - `#[arg(long)] http: bool` — Enable HTTP server even if `http.enabled = false` in `config.toml`.
  - `#[arg(long, value_name = "ADDR")] bind: Option<String>` — Override `http.bind`.
  - `#[arg(long)] allow_insecure_no_auth: bool` — Allow binding non-loopback with `auth_required = false`.
- When HTTP is enabled:
  1. Parse `bind: SocketAddr` and enforce `validate_bind_policy(bind, auth_required, args.allow_insecure_no_auth)` **before** binding!
  2. Load `AuthState` from `<data_dir>/http_auth.json` and call `bootstrap_from_env()` (`DSOT_HTTP_PASSWORD`).
  3. Bind `TcpListener::bind(bind)` and log/emit the HTTP URL (and note if in Setup Mode!).
  4. Run Iroh `DsotNode` + `axum::serve(...).with_graceful_shutdown(...)` concurrently; on `Ctrl+C`/`SIGTERM`, gracefully stop both HTTP and Iroh.
  5. Note: if `config.network.enabled == false` while `--http` is enabled, allow HTTP-only serving cleanly (no need to fail just because Iroh P2P is disabled).

---

## Acceptance Criteria

- [ ] `GET /api/v1/storage/status`, `POST /api/v1/storage/scan`, `GET /api/v1/files`, `GET /api/v1/devices`, `GET /api/v1/config`, and `PATCH /api/v1/config` all work cleanly over HTTP.
- [ ] `PATCH /api/v1/config` preserves `# comments` in `config.toml`, never leaks secrets in responses, and returns `400` on invalid patches without corrupting `config.toml`.
- [ ] `dsot serve --http --bind 127.0.0.1:0` starts cleanly and responds to `GET /api/v1/health`.
- [ ] `dsot serve --http --bind 0.0.0.0:8080` fails cleanly when `auth_required = false` and `--allow-insecure-no-auth` is omitted.
- [ ] End-to-end tests in `apps/cli/tests/cli_http_api.rs` pass offline.

---

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```
