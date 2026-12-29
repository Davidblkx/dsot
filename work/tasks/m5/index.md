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
| [ ] | [001-dual-logging-and-http-config.md](./001-dual-logging-and-http-config.md) | `fern` dual console+file logging (`crates/core/src/logging.rs`) and `[http]` config section + env overrides + template | — |
| [ ] | [002-comment-preserving-config-editor.md](./002-comment-preserving-config-editor.md) | `ConfigEditor` + `ConfigPatch` (`crates/core/src/config/edit.rs`) with atomic validation & comment preservation; refactor `remap_local_volume` | 001 |
| [ ] | [003-http-auth-and-cli.md](./003-http-auth-and-cli.md) | Device-local `<data_dir>/http_auth.json` (Argon2id password + BLAKE3 API tokens, never in SQLite), in-memory sessions, first-run Setup Mode, bind-safety guard, `dsot http {set-password, token}` | 001 |
| [ ] | [004-http-api-library-catalog-inbox.md](./004-http-api-library-catalog-inbox.md) | `axum` router, auth middleware, JSON error envelope, `/api/v1/{health, auth/*, search, artists, release-groups, releases, recordings, tracks, catalog/*, inbox/*}` | 003 |
| [ ] | [005-http-api-storage-files-devices-config.md](./005-http-api-storage-files-devices-config.md) | `/api/v1/{storage/*, files/*, devices/*, sync, config}` endpoints + `dsot serve --http` wiring + end-to-end HTTP API tests | 002, 004 |
| [ ] | [006-web-zip-installer-and-static-serving.md](./006-web-zip-installer-and-static-serving.md) | `dsot web install` (SHA-256 verification, zip-slip guard, atomic swap) and SPA static file serving in `dsot serve` + offline tests | 005 |
| [ ] | [007-docker-packaging.md](./007-docker-packaging.md) | Multi-stage `Dockerfile`, `.dockerignore`, `docker-compose.yml`, and server/Docker docs in `README.md` | 006 |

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
