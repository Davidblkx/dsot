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
| [x] | [001-mirror-config-and-throttle.md](./001-mirror-config-and-throttle.md) | Per-volume `auto_mirror` (local + S3, rejected on `read_only`), `mirror_max_concurrent`, `mirror_max_bytes_per_sec`, `ConfigEditor`, and `BandwidthLimiter` unit tests | — |
| [x] | [002-mirror-engine-and-background-runner.md](./002-mirror-engine-and-background-runner.md) | `crates/core/src/files/mirror.rs` (newest-first sweep, peer failover, atomic placement/S3 upload), `crates/core/src/app/mirror.rs` (`SyncCompleted` + periodic runner, live `MirrorStatus`), 2-node Iroh tests | 001 |
| [x] | [003-cli-http-desktop-and-ffi-mirror.md](./003-cli-http-desktop-and-ffi-mirror.md) | `dsot storage mirror` + `status` updates, HTTP `/api/v1/storage/mirror*`, Tauri Desktop commands, and UniFFI `crates/ffi` bindings + tests | 002 |
| [x] | [004-web-desktop-android-mirror-ui-and-docs.md](./004-web-desktop-android-mirror-ui-and-docs.md) | Storage mirror status card + "Mirror Now" + Settings controls in `apps/web` and `apps/android`, Vitest & Android unit tests, and `docs/` updates | 003 |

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

### Task 002 — `mirror_storages` instead of `mirror_volume`
- **Spec said:** `mirror_volume` fills one volume.
- **Implemented instead:** `mirror_targets` checks the names, and `mirror_storages` fills them one after the other within one run.
- **Why:** Devices and buckets that do not respond are then left alone for the whole run, not once per storage.
- **Impact on downstream tasks:** None.

### Task 002 — More in `MirrorStatus` and `MirrorReport`
- **Spec said:** `MirrorStatus` without errors; `App::mirror_status() -> MirrorStatus`.
- **Implemented instead:** Both also have `errors`, and the report has `stopped`. `mirror_status()` is `async` and returns a `Result`.
- **Why:** A full disk or missing S3 credentials would not be seen anywhere. The pending count reads the database, which can fail and should not block.
- **Impact on downstream tasks:** All interfaces show the errors.

### Task 002 — When runs end
- **Spec said:** Cancels cleanly on `App::close()` / `stop_network()`.
- **Implemented instead:** There is no `App::close()`; `stop_network()` ends runs. So do changed storage settings, which start over with the new ones, and pairing with replace. A storage that refuses three files is given up for the run.
- **Why:** A run could otherwise go on for hours with old settings, or download everything again and again for a disk that is full.
- **Impact on downstream tasks:** `POST /storage/mirror` and its equivalents may answer with `stopped: true`.

### Task 002 — Throttling covers uploads, and the cache is only passed through
- **Spec said:** The limiter paces downloads.
- **Implemented instead:** It also paces uploads to S3. Files are downloaded into the cache, placed, and then removed from the cache unless they are pinned or could not be placed.
- **Why:** Uploads are what fills a home connection. Without the clean-up, mirroring would push everything else out of the cache.
- **Impact on downstream tasks:** None.

### Task 003 — `mirror_now` works for every managed storage
- **Spec said:** Runs a sweep of a volume.
- **Implemented instead:** A named storage only has to be `managed`. Without a name, all with `auto_mirror` are filled, and it is an error if there are none.
- **Why:** Useful to fill a player once, without turning on automatic mirroring.
- **Impact on downstream tasks:** The storage status has `mirror_pending` only for storages with `auto_mirror`.

### Task 004 — `DsotRepository.restart()` on Android stops the network first
- **Spec said:** Nothing.
- **Implemented instead:** Restarting ends a mirror run before it waits for running calls.
- **Why:** Saving settings that need a restart would otherwise wait until everything is mirrored.
- **Impact on downstream tasks:** None.

### Task 004 — Files whose tags are rewritten are kept twice
- **Spec said:** Nothing.
- **Implemented instead:** The mirror gets the new version and keeps the old one, which the next scan of the mirror adds to the library as a separate file.
- **Why:** Mirroring never deletes or replaces files. Which copy can go is not known for sure.
- **Impact on downstream tasks:** Documented in `docs/guide/storage.md`.
