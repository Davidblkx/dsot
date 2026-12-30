# Milestone 12 (`m12`) — Task Index & Implementation Log

- **Parent Plan:** [Plan 012: Milestone 12 — Network-First P2P Sync, Replace-on-Join, Automatic Sync & Dangling File Cleanup](../../plans/012-milestone-12-network-sync-and-dangling-files.md)
- **Resolves Bug:** [work/bugs/sync.md](../../bugs/sync.md)
- **Relevant ADRs:**
  - [ADR 001: Single-SQLite Storage, Cell-Level LWW Sync, and Schema Evolution](../../../docs/adr/001-sync-and-schema-evolution.md)
  - [ADR 003: Library-First Hybrid Runtime, Node Modes, and Iroh Relays](../../../docs/adr/003-runtime-and-node-topology.md)
  - [ADR 004: Digital Audio Files, Storage Volumes, Health/Priority Resolution, and Pluggable Backends](../../../docs/adr/004-digital-files-and-storage-backends.md)

---

## Instructions for Implementors

Before writing code for any task in `work/tasks/m12/`:

1. **Read context first:** Review [README.md](../../../README.md), [AGENTS.md](../../../AGENTS.md), [Plan 012](../../plans/012-milestone-12-network-sync-and-dangling-files.md), [work/bugs/sync.md](../../bugs/sync.md), and your specific task file.
2. **Check the Spec Changes & Deviations Log below** *before* starting.
3. **Respect core safety invariants:**
   - **NEVER delete physical audio files during sync or replace-on-join.** Local catalog replacement touches SQLite only; physical files are only removed by the explicit dangling-files tool on `managed` local volumes.
   - **NEVER waste a one-time pairing ticket** when `replace == false` and local library is non-empty: check `is_empty()` / `library_id` *before* connecting/redeeming the ticket!
   - **NEVER wipe local SQLite before the host accepts the ticket** when `replace == true`: redeem the ticket with the host first, then atomically replace SQLite in one transaction.
   - **Dangling file cleanup is strictly for `managed` local volumes**—never scan or delete files in `read_only` volumes or S3 buckets, and guard against path traversal (`..`).
   - Keep `schema_epoch = 1` (no breaking schema migrations).
   - Keep code hygiene limits (≤ 300 prod / ≤ 500 total lines per `.rs` file in `src/`, ≤ 80 lines/fn, cognitive complexity ≤ 15, ≤ 6 args, zero `unwrap`/`expect`/`panic` in prod).
4. **Verify before finishing:**
   ```bash
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   npm --prefix apps/web run check && npm --prefix apps/web run test && npm --prefix apps/web run build
   cargo clippy --locked --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings
   cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
   (cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug)
   ```
5. **Update this index when done:**
   - Mark your task's status in the table below (`[ ]` → `[x]`).
   - Log any intentional deviation in the **Spec Changes & Deviations Log** below.
   - Do **not** commit or push unless the user explicitly asks you to.

---

## Task Checklist & Dependency Order

> Tasks **002** and **003** can run in parallel once **001** is complete; Tasks **005** and **006** can run in parallel once **004** is complete!

| Done | Task | Summary | Depends On |
| :---: | --- | --- | --- |
| [ ] | [001-replace-on-join-and-network-sync.md](./001-replace-on-join-and-network-sync.md) | `local_data_summary`, `replace_library`, safe ticket-preserving `App::pair(ticket, replace)`, host-side propagation on `Paired`, smart `App::sync_network`, 3-node integration tests | — |
| [ ] | [002-auto-sync-engine-and-config.md](./002-auto-sync-engine-and-config.md) | `[network]` auto-sync settings (`auto_sync_on_start = true`, `auto_sync_interval_secs = 900`, `auto_sync_debounce_secs = 10`), `ConfigEditor` support, `AutoSyncTask`, unit tests | 001 |
| [ ] | [003-dangling-physical-files-core-and-cli.md](./003-dangling-physical-files-core-and-cli.md) | `crates/core/src/files/dangling.rs`, `App::{find_dangling_files, delete_dangling_files}`, `dsot device pair --replace`, `dsot file dangling [--delete]`, offline tests | 001 |
| [ ] | [004-http-desktop-and-ffi-sync-and-dangling.md](./004-http-desktop-and-ffi-sync-and-dangling.md) | HTTP `/api/v1/{devices/pair, storage/dangling*}`, Tauri Desktop commands, and UniFFI `crates/ffi` bindings + tests | 002, 003 |
| [ ] | [005-web-and-desktop-network-sync-and-dangling-ui.md](./005-web-and-desktop-network-sync-and-dangling-ui.md) | Network-first Devices UI + replace-on-join confirmation modal, Settings → Network auto-sync controls, Settings → Storage dangling-files tool, app version in left sidebar, Vitest tests | 004 |
| [ ] | [006-android-network-sync-dangling-ui-and-docs.md](./006-android-network-sync-dangling-ui-and-docs.md) | Android Devices replace-on-join dialog + foreground auto-sync lifecycle + Settings auto-sync, dangling-files & app version UI + unit tests, resolve `work/bugs/sync.md`, update docs | 004 |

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
