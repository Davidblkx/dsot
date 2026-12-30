# Milestone 5 (`m5`) — Task Index & Implementation Log

- **Parent Plan:** [Plan 005: Milestone 5 — Logging, Config Editor, HTTP REST API + Auth, Web Bundle Installer, and Docker](../../plans/005-milestone-5-server-api-and-foundations.md)
- **Relevant ADRs:**
  - [ADR 002: Layered, Resilient Device Configuration](../../../docs/adr/002-configuration.md)
  - [ADR 003: Library-First Hybrid Runtime, Node Modes, and Iroh Relays](../../../docs/adr/003-runtime-and-node-topology.md)
  - [ADR 007: Multi-Binary Architecture, HTTP REST API, and Auth](../../../docs/adr/007-multi-binary-architecture-http-api-and-auth.md)

---

## Instructions for Implementors

Before writing code for any task in `work/tasks/m5/`:

1. **Read context first:** Review [README.md](../../../README.md), [AGENTS.md](../../../AGENTS.md), [ADR 007](../../../docs/adr/007-multi-binary-architecture-http-api-and-auth.md), and your specific task file.
2. **Check the Spec Changes & Deviations Log below** *before* starting—an earlier task may have intentionally adjusted a type signature, crate version, or helper that your task depends on.
3. **Respect task boundaries & crate separation:**
   - Keep `dsot-core` strictly free of HTTP server crates (`axum`, `tower-http`), auth crates (`argon2`), and zip extraction crates (`zip`). Those belong in `apps/cli` so future mobile/FFI builds stay lean.
   - **Never store passwords, API tokens, or session tokens in `dsot.db` (SQLite).** All HTTP auth state lives exclusively in the device-local `<data_dir>/http_auth.json` (mode `0600` on Unix) and in-memory sessions.
   - Keep `schema_epoch = 1`—Milestone 5 adds zero SQLite migrations.
4. **Follow TDD, core invariants, and structural guardrails:**
   - Offline-testable tests (no live network requests in `cargo test`; use `tower::ServiceExt::oneshot` or local `tokio::net::TcpListener`).
   - Keep code modular: functions ≤ 80 lines, cognitive complexity ≤ 15, ≤ 6 args, source files ≤ 300 production lines / ≤ 500 total lines, no `.unwrap()`/`.expect()`/`panic!()`/`todo!()` in production code, and no `println!`/`eprintln!` in `dsot-core`. Refactor instead of adding `#[allow(clippy::...)]`.
5. **Verify before finishing:**
   ```bash
   cargo test --workspace
   cargo clippy --workspace --all-targets -- -D warnings
   ```
6. **Update this index when done:**
   - Mark your task's status in the table below (`[ ]` → `[x]`).
   - Log any intentional deviation from the plan or task spec in the **Spec Changes & Deviations Log** below.
   - Do **not** commit or push unless the user explicitly asks you to.

---

## Task Checklist & Dependency Order

> Tasks **001**, **002**, and **003** can be started in parallel (002 and 003 do not strictly depend on 001's logging, though 002 adds `[http]` patch fields from 001—doing **001** first keeps merges cleanest).

| Done | Task | Summary | Depends On |
| :---: | --- | --- | --- |
| [x] | [001-dual-logging-and-http-config.md](./001-dual-logging-and-http-config.md) | `fern` dual console+file logging (`crates/core/src/logging.rs`) and `[http]` config section + env overrides + template | — |
| [x] | [002-comment-preserving-config-editor.md](./002-comment-preserving-config-editor.md) | `ConfigEditor` + `ConfigPatch` (`crates/core/src/config/edit.rs`) with atomic validation & comment preservation; refactor `remap_local_volume` | 001 |
| [x] | [003-http-auth-and-cli.md](./003-http-auth-and-cli.md) | Device-local `<data_dir>/http_auth.json` (Argon2id password + BLAKE3 API tokens, never in SQLite), in-memory sessions, first-run Setup Mode, bind-safety guard, `dsot http {set-password, token}` | 001 |
| [x] | [004-http-api-library-catalog-inbox.md](./004-http-api-library-catalog-inbox.md) | `axum` router, auth middleware, JSON error envelope, `/api/v1/{health, auth/*, search, artists, release-groups, releases, recordings, tracks, catalog/*, inbox/*}` | 003 |
| [x] | [005-http-api-storage-files-devices-config.md](./005-http-api-storage-files-devices-config.md) | `/api/v1/{storage/*, files/*, devices/*, sync, config}` endpoints + `dsot serve --http` wiring + end-to-end HTTP API tests | 002, 004 |
| [x] | [006-web-zip-installer-and-static-serving.md](./006-web-zip-installer-and-static-serving.md) | `dsot web install` (SHA-256 verification, zip-slip guard, atomic swap) and SPA static file serving in `dsot serve` + offline tests | 005 |
| [x] | [007-docker-packaging.md](./007-docker-packaging.md) | Multi-stage `Dockerfile`, `.dockerignore`, `docker-compose.yml`, and server/Docker docs in `README.md` | 006 |

---

## Spec Changes & Deviations Log

Record every intentional deviation from the plan or task specification here so reviewers and downstream implementors stay aligned.

### Entry Template

```markdown
### Task NNN — <Short summary of change>
- **Spec said:** <What the task or plan originally specified>
- **Implemented instead:** <What was actually implemented>
- **Why:** <Concrete technical reason, crate constraint, or edge case discovered>
- **Impact on downstream tasks:** <None, or list affected task numbers and what they should do>
```

### All tasks — One shared application layer, `dsot_core::app::App`
- **Spec said:** HTTP handlers get an `AppState` with the store, configuration, catalogs, node and so on, and use core services directly.
- **Implemented instead:** `crates/core/src/app/` has everything a user interface can do (library, catalogs, inbox, storage, files, devices, configuration) as methods of `App`. HTTP handlers only translate requests. `AppState` is `App` plus what is about HTTP. Parts of the command line now use the same functions.
- **Why:** The desktop app (M6) and the FFI (M7) need exactly the same operations; otherwise each would be written three times.
- **Impact on downstream tasks:** M6 task 006 and M7 task 001 should wrap `App` instead of building their own state.

### Task 001 — Logging
- **Spec said:** Replace `env_logger` in the workspace.
- **Implemented instead:** `dsot-cli` does not use it anymore, but it is still a workspace dependency. `RUST_LOG` still works.
- **Why:** The examples of `music_brainz` use it.
- **Impact on downstream tasks:** None.

### Task 002 — Configuration editor
- **Spec said:** `ConfigEditor` works on a path and a data folder; `cache_max_mb`, `access_key`, `secret_key`; `"[REDACTED]"` marks unchanged secrets.
- **Implemented instead:** It takes `ConfigLoadOptions` and returns the reloaded configuration of all layers. The fields are named like in `config.toml`: `cache_max_bytes`, `cache_priority`, `access_key_id`, `secret_access_key`. Secrets are shown as `***`; both `***` and `[REDACTED]` are ignored in patches. `null` removes a setting. Unknown fields are refused. A patch is only refused for values that it makes invalid itself, not for older mistakes in the file.
- **Why:** Variables still win over the file, so only a full reload tells what is in effect; and a mistake elsewhere in the file must not block repairing it.
- **Impact on downstream tasks:** Interfaces use these names, and leave out secrets that were not changed.

### Task 003 — Authentication
- **Spec said:** State is loaded at the start; tokens record their last use.
- **Implemented instead:** `http_auth.json` is read for every check and changed under a file lock (`http_auth.lock`), so `dsot http` works while the server runs. A new password ends all sessions, also if another process set it. The last use of a token is exact to a minute. A damaged file is an error and never reopens the setup. `DSOT_HTTP_PASSWORD` only sets a missing password. `argon2` is 0.5, `tower-http` 0.6 and `zip` 2, as in the spec, though newer ones exist.
- **Why:** Otherwise a running server would overwrite changes of the command line, and revoked tokens would keep working.
- **Impact on downstream tasks:** None.

### Tasks 004 and 005 — API
- **Spec said:** Errors use 400, 401, 404, 409, 422 and 500.
- **Implemented instead:** Also 403 (see below), 405, 413 and 415, 502 for problems of catalogs, buckets and other devices, and 503 if networking or a storage is not available. Without `http.auth_required`, requests with a foreign `Origin` are refused, and with a `Host` other than this machine unless `--allow-insecure-no-auth` is given. `--bind` implies `--http`. HTTP also works with `network.enabled = false`.
- **Why:** Without a login, any web page open in a browser on the same machine could control the library (CSRF, DNS rebinding).
- **Impact on downstream tasks:** A development server has to forward `/api` with its own `Host` and `Origin`, or use a login.

### Task 006 — Web interface
- **Spec said:** Install into `http.web_dir`; missing pages fall back to `index.html`.
- **Implemented instead:** Additionally, a folder that has other files is never replaced; missing files under `/assets/` are 404 instead of `index.html`; responses have a content security policy.
- **Why:** A mistake in `http.web_dir` could delete somebody's files, and an old page asking for a removed script would get HTML.
- **Impact on downstream tasks:** The build has to put files with hashed names in `assets/`, and cannot use inline scripts.

### Task 007 — Docker
- **Spec said:** Configuration by variables.
- **Implemented instead:** The image also sets `XDG_CONFIG_HOME=/data/config`. Folders of music have to be added to the configuration there.
- **Why:** Changes through the API would be lost with the container, and storages cannot be set by variables.
- **Impact on downstream tasks:** M6 task 007 adds the web interface to `/opt/dsot/web`.
