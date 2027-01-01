# Milestone 18 (`m18`) — Task Index & Implementation Log

- **Parent Plan:** [Plan 018: Milestone 18 — Network-Wide Synced Library Settings](../../plans/018-milestone-18-network-synced-settings.md)
- **Relevant ADRs:**
  - [ADR 001: Sync and Schema Evolution](../../../docs/adr/001-sync-and-schema-evolution.md)
  - [ADR 002: Layered, Resilient Device Configuration](../../../docs/adr/002-configuration.md)
  - [ADR 010: First-Party Persistent Queues, Playlists, and Fast Queue Sync](../../../docs/adr/010-queues-and-playlists.md)

---

## Instructions for Implementors

Before writing code for any task in `work/tasks/m18/`:

1. **Read context first:** Review [README.md](../../../README.md), [AGENTS.md](../../../AGENTS.md), [Plan 018](../../plans/018-milestone-18-network-synced-settings.md), and your specific task file.
2. **Check the Spec Changes & Deviations Log below** *before* starting.
3. **Respect core safety & hygiene invariants:**
   - **Additive schema evolution only:** `008_library_settings.sql` keeps `schema_epoch = 1`; use **deterministic UUIDv5 `EntityId` per `setting_key`** so concurrent edits across devices target the exact same `row_id` and converge cleanly via LWW HLC.
   - **Secret hygiene:** Never return raw `discogs.token` or `github.token` plaintext in `ConfigView` or HTTP/FFI responses, and never log them. Never sync `http_auth.json` or S3 credentials.
   - **Precedence:** Always enforce `DSOT_*` env var > synced SQLite setting > `config.toml` fallback > built-in default.
   - **Audio feature gating:** Keep `crates/ffi` and `dsot-cli --no-default-features` free of desktop audio deps.
   - **Code hygiene limits:** ≤ 300 non-test lines / ≤ 500 total lines per `.rs` file under `crates/*/src` and `apps/*/src`, ≤ 80 lines per function, cognitive complexity ≤ 15, ≤ 6 args, zero `.unwrap()`/`.expect()`/`panic!()` in prod code.
4. **Verify before finishing:**
   ```bash
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo clippy -p dsot-cli --no-default-features --all-targets -- -D warnings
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
| [x] | [001-synced-library-settings-schema-and-core.md](./001-synced-library-settings-schema-and-core.md) | Migration `008_library_settings.sql`, deterministic UUIDv5 `LibrarySetting` CRDT entity, precedence (`env > synced > config.toml > default`), live reload on `App::patch_config` & `NodeEvent::SyncCompleted`, 2-node Iroh sync tests | — |
| [x] | [002-cli-http-desktop-and-ffi-synced-settings.md](./002-cli-http-desktop-and-ffi-synced-settings.md) | `ConfigView` effective/synced metadata, `dsot config show` synced indicators, CLI/HTTP/Desktop/FFI tests verifying synced Playback/Catalog/GitHub settings & token redaction | 001 |
| [x] | [003-web-desktop-android-ui-and-docs.md](./003-web-desktop-android-ui-and-docs.md) | "Synced across devices" badges & env-override notes on Playback, Catalogs, and GitHub in Web/Desktop & Android Settings, Vitest + Android unit tests, and `docs/` updates | 002 |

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

### Task 001 — Remote changes are picked up on reading, not by a background watcher
- **Spec said:** A watcher in `App` reloads the configuration on `NodeEvent::SyncCompleted`.
- **Implemented instead:** `DsotStore` publishes the shared settings (`tokio::sync::watch`) after every commit that changes one. `App::state()` compares that with what it last used, and rebuilds the effective configuration and `ProviderChain` if it is new.
- **Why:** `SyncCompleted` is only sent for syncs that *another* device started. This way nothing can be missed (own syncs, pairing, a replaced library), and there is no task to start or stop.
- **Impact on downstream tasks:** None.

### Task 001 — `dsot.db` can only be read by its owner
- **Spec said:** Nothing.
- **Implemented instead:** `dsot.db`, `-wal`, and `-shm` get mode `0600` on Unix each time the library is opened.
- **Why:** The database now holds the Discogs and GitHub tokens, and used to be readable by every user of the computer (`0644`). `config.toml` and `device.key` are `0600` already.
- **Impact on downstream tasks:** Documented in Task 003.

### Task 001 — Empty environment variables do not override synced values
- **Spec said:** A `DSOT_*` variable always wins.
- **Implemented instead:** Only if it is not blank.
- **Why:** The documented `docker-compose.yml` passes `DSOT_DISCOGS_TOKEN: ${DSOT_DISCOGS_TOKEN:-}`, so the variable is empty on most servers and would hide the synced token.
- **Impact on downstream tasks:** None.

### Task 001 — Shared settings do not count as a library when joining
- **Spec said:** Nothing.
- **Implemented instead:** `DsotStore::is_empty` ignores `library_settings`. When such a device joins a network, its settings are merged, and the newest value wins.
- **Why:** Otherwise, entering a token before pairing would refuse the pairing with `library_not_empty` and a list of zeros.
- **Impact on downstream tasks:** Documented in `docs/guide/sync.md`.

### Task 001 — `base_url` of Deezer and Discogs stays local
- **Spec said:** They are not in the list of synced keys, while the whole `[catalog]` section is called synced elsewhere.
- **Implemented instead:** They stay in `config.toml`; a patch of `[catalog]` is split.
- **Why:** The list of keys is the more precise part of the plan.
- **Impact on downstream tasks:** None; no user interface shows them.

### Task 002 — One-shot CLI commands use synced settings too, without the lock
- **Spec said:** Show them in `dsot config show`.
- **Implemented instead:** All commands use them (`catalog`, `mb`, `file import`, `artist enrich`, `play`). `read_synced_settings` opens the database read-only, so this also works while `dsot serve` is running, and creates nothing if there is no library.
- **Why:** Otherwise, the same library would behave differently in the CLI.
- **Impact on downstream tasks:** None.

### Task 002 — `dsot config set-shared` and `unset-shared`
- **Spec said:** Optional in the plan, not mentioned in the task.
- **Implemented instead:** Both commands. The value can come from standard input, to keep tokens out of the shell history.
- **Why:** A synced value hides the one in `config.toml`, so without them a server without a user interface could neither change a synced setting nor go back to its file.
- **Impact on downstream tasks:** Documented in Task 003.
