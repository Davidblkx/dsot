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
| [ ] | [001-synced-library-settings-schema-and-core.md](./001-synced-library-settings-schema-and-core.md) | Migration `008_library_settings.sql`, deterministic UUIDv5 `LibrarySetting` CRDT entity, precedence (`env > synced > config.toml > default`), live reload on `App::patch_config` & `NodeEvent::SyncCompleted`, 2-node Iroh sync tests | — |
| [ ] | [002-cli-http-desktop-and-ffi-synced-settings.md](./002-cli-http-desktop-and-ffi-synced-settings.md) | `ConfigView` effective/synced metadata, `dsot config show` synced indicators, CLI/HTTP/Desktop/FFI tests verifying synced Playback/Catalog/GitHub settings & token redaction | 001 |
| [ ] | [003-web-desktop-android-ui-and-docs.md](./003-web-desktop-android-ui-and-docs.md) | "Synced across devices" badges & env-override notes on Playback, Catalogs, and GitHub in Web/Desktop & Android Settings, Vitest + Android unit tests, and `docs/` updates | 002 |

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
