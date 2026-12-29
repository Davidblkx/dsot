# Milestone 6 (`m6`) — Task Index & Implementation Log

- **Parent Plan:** [Plan 006: Milestone 6 — Shared Design System, Svelte Web UI, Tauri v2 Desktop, and Docker Web Bundle](../../plans/006-milestone-6-web-and-desktop-apps.md)
- **Prerequisite Milestone:** [Milestone 5 (`m5`)](../m5/index.md) (must be completed before implementing M6)
- **Relevant ADRs:**
  - [ADR 002: Layered, Resilient Device Configuration](../../../docs/adr/002-configuration.md)
  - [ADR 007: Multi-Binary Architecture, HTTP REST API, and Auth](../../../docs/adr/007-multi-binary-architecture-http-api-and-auth.md)

---

## Instructions for Implementors

Before writing code for any task in `work/tasks/m6/`:

1. **Read context first:** Review [README.md](../../../README.md), [AGENTS.md](../../../AGENTS.md), [ADR 007](../../../docs/adr/007-multi-binary-architecture-http-api-and-auth.md), [work/tasks/m5/index.md](../m5/index.md) (including its Deviations Log!), and your specific task file.
2. **Check the Spec Changes & Deviations Log below** *before* starting.
3. **Respect workspace & hygiene boundaries:**
   - Keep `apps/web` (TypeScript + Svelte 5 + Vite) and `apps/desktop` (Tauri v2) cleanly isolated so `cargo test --workspace` continues running fast and pure Rust without requiring Node or WebKitGTK.
   - Keep `apps/web` 100% transport-agnostic behind the `DsotClient` interface (`HttpDsotClient` vs `TauriDsotClient`) — never call `fetch` or `invoke` directly inside Svelte view components.
   - Keep Rust code in `apps/desktop/src-tauri/` compliant with workspace Clippy guardrails (≤ 80 lines/fn, ≤ 300 prod lines/file, zero `unwrap`/`expect`/`panic` in production code, zero SQL in Tauri commands — call `dsot-core` services directly).
   - Never send `"[REDACTED]"` placeholders back in `ConfigPatch` secret fields.
4. **Verify before finishing:**
   - Frontend: `npm --prefix apps/web run check && npm --prefix apps/web run test && npm --prefix apps/web run build`
   - Rust workspace: `cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings`
   - Desktop (Task 006+): `cargo clippy --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings`
5. **Update this index when done:**
   - Mark your task's status in the table below (`[ ]` → `[x]`).
   - Log any intentional deviation in the **Spec Changes & Deviations Log** below.
   - Do **not** commit or push unless the user explicitly asks you to.

---

## Task Checklist & Dependency Order

> Tasks **002**, **003**, **004**, and **005** can run in parallel once **001** is complete!

| Done | Task | Summary | Depends On |
| :---: | --- | --- | --- |
| [ ] | [001-design-tokens-and-web-scaffold.md](./001-design-tokens-and-web-scaffold.md) | `docs/design/tokens.json`, Svelte 5 + TS + Vite scaffold, responsive shell, and `DsotClient` (`HttpDsotClient` + `TauriDsotClient`) | M5 complete |
| [ ] | [002-web-auth-setup-library-and-search.md](./002-web-auth-setup-library-and-search.md) | First-run password setup, Login/Logout, global FTS5 search, Artists/Release Groups/Releases/Tracks browsing & CRUD | 001 |
| [ ] | [003-web-catalog-and-inbox.md](./003-web-catalog-and-inbox.md) | Multi-provider Catalog search/import (Deezer, MusicBrainz, Discogs) and Inbox triage views | 001 |
| [ ] | [004-web-storage-files-and-devices.md](./004-web-storage-files-and-devices.md) | Storage health dashboard, Scan/Organize/Import folder flows, Blob cache, and Device pairing/Sync UI | 001 |
| [ ] | [005-web-settings-config-editor.md](./005-web-settings-config-editor.md) | Comment-preserving `config.toml` Settings UI, `ConfigWarning` banners, and API token management | 001 |
| [ ] | [006-tauri-desktop-app.md](./006-tauri-desktop-app.md) | `apps/desktop` (Tauri v2) in-process `dsot-core` backend, dual logging, native folder picker, macOS/Windows/Linux bundle config | 002, 003, 004, 005 |
| [ ] | [007-web-zip-packaging-and-docker-bundle.md](./007-web-zip-packaging-and-docker-bundle.md) | `dsot-web-v<version>.zip` + `.sha256` script, `dsot web install` smoke test, and `Dockerfile` Node build stage | 006 |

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
