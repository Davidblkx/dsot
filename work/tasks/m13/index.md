# Milestone 13 (`m13`) — Task Index & Implementation Log

- **Parent Plan:** [Plan 013: Milestone 13 — Automatic Storage Mirroring (`auto_mirror`) with Polite Bandwidth Throttling](../../plans/013-milestone-13-auto-mirroring-storage.md)
- **Relevant ADRs:**
  - [ADR 004: Digital Audio Files, Storage Volumes, Health/Priority Resolution, and Pluggable Backends](../../../docs/adr/004-digital-files-and-storage-backends.md)

---

## Instructions for Implementors

Before writing code for any task in `work/tasks/m13/`:

1. **Read context first:** Review [README.md](../../../README.md), [AGENTS.md](../../../AGENTS.md), [Plan 013](../../plans/013-milestone-13-auto-mirroring-storage.md), and your specific task file.
2. **Check the Spec Changes & Deviations Log below** *before* starting.
3. **Respect core safety & hygiene invariants:**
   - **Never mirror into a `read_only` volume** (`auto_mirror = true` on `read_only` must produce `ConfigWarning::InvalidValue` and fall back to `false`).
   - **Never hold the SQLite store lock during network/file I/O** while downloading/uploading mirrored files.
   - **Always verify BLAKE3 before moving a mirrored file into a managed volume** (atomic placement via temp file; partial files from disconnected peers are cleaned up cleanly).
   - Keep `schema_epoch = 1` (zero SQLite migrations needed!).
   - Keep Rust code hygiene limits (≤ 300 prod / ≤ 500 total lines per `.rs` file in `src/`, ≤ 80 lines/fn, cognitive complexity ≤ 15, ≤ 6 args, zero `unwrap`/`expect`/`panic` in prod).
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

| Done | Task | Summary | Depends On |
| :---: | --- | --- | --- |
| [ ] | [001-mirror-config-and-throttle.md](./001-mirror-config-and-throttle.md) | Per-volume `auto_mirror` (local + S3, rejected on `read_only`), `mirror_max_concurrent`, `mirror_max_bytes_per_sec`, `ConfigEditor`, and `BandwidthLimiter` unit tests | — |
| [ ] | [002-mirror-engine-and-background-runner.md](./002-mirror-engine-and-background-runner.md) | `crates/core/src/files/mirror.rs` (newest-first sweep, peer failover, atomic placement/S3 upload), `crates/core/src/app/mirror.rs` (`SyncCompleted` + periodic runner, live `MirrorStatus`), 2-node Iroh tests | 001 |
| [ ] | [003-cli-http-desktop-and-ffi-mirror.md](./003-cli-http-desktop-and-ffi-mirror.md) | `dsot storage mirror` + `status` updates, HTTP `/api/v1/storage/mirror*`, Tauri Desktop commands, and UniFFI `crates/ffi` bindings + tests | 002 |
| [ ] | [004-web-desktop-android-mirror-ui-and-docs.md](./004-web-desktop-android-mirror-ui-and-docs.md) | Storage mirror status card + "Mirror Now" + Settings controls in `apps/web` and `apps/android`, Vitest & Android unit tests, and `docs/` updates | 003 |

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
