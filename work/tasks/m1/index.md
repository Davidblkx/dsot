# Milestone 1 (`m1`) — Task Index & Implementation Log

- **Parent Plan:** [Plan 001: Milestone 1 — Foundation, Library Organization, and Sync Engine](../../plans/001-milestone-1-foundation.md)
- **Relevant ADRs:**
  - [ADR 001: Single-SQLite Storage, Cell-Level LWW Sync, and Schema Evolution](../../../docs/adr/001-sync-and-schema-evolution.md)
  - [ADR 002: Layered, Resilient Device Configuration](../../../docs/adr/002-configuration.md)
  - [ADR 003: Library-First Hybrid Runtime, Node Modes, and Iroh Relays](../../../docs/adr/003-runtime-and-node-topology.md)

---

## Instructions for Implementors

Before writing code for any task in `work/tasks/m1/`:

1. **Read context first:** Review [README.md](../../../README.md), [AGENTS.md](../../../AGENTS.md), the relevant ADRs above, and your specific task file.
2. **Check the Spec Deviations & Implementation Notes section below** *before* starting—an earlier task may have intentionally adjusted a type signature, crate version, or table detail that your task depends on.
3. **Respect task boundaries:** Stick to the files/modules listed in scope and obey the explicit non-goals. Do not refactor unrelated modules.
4. **Follow TDD, core invariants, and structural guardrails:**
   - Single-SQLite ACID storage (`rusqlite` `bundled`; no `redb`).
   - Internal `EntityId` (UUIDv7) primary keys; optional `Mbid`.
   - Transport-agnostic sync (`crates/core/src/sync/` must never depend on `iroh`).
   - Offline-testable tests (no live MusicBrainz or external Iroh relay calls in `cargo test`).
   - Keep code modular: functions ≤ 80 lines, cognitive complexity ≤ 15, ≤ 6 args, source files ≤ 300 production lines / ≤ 500 total lines, no `.unwrap()`/`.expect()`/`panic!()`/`todo!()` in production code, and no `println!`/`eprintln!` in `dsot-core`. Refactor instead of adding `#[allow(clippy::...)]`.
5. **Verify before finishing:** Run both commands and ensure zero failures and zero warnings:
   ```bash
   cargo test --workspace
   cargo clippy --workspace --all-targets -- -D warnings
   ```
6. **Update this index when done:**
   - Mark your task's status in the table below (`[ ]` → `[x]`).
   - If you changed **anything** compared to the task spec or plan (crate versions, field/column names, error variants, protocol details, CLI flags, etc.), record it in the **Spec Changes & Deviations Log** below with *what* changed, *why*, and *which downstream tasks* are affected.
   - Do **not** commit or push unless the user explicitly asks you to.

---

## Task Checklist & Dependency Order

> Tasks **001**, **002**, and **003** have no dependencies and can be implemented in parallel.

| Done | Task | Summary | Depends On |
| :---: | --- | --- | --- |
| [x] | [001-device-config.md](./001-device-config.md) | `dsot-core::config` (`bakunin_config`, per-field resilience, `relay_urls`) & `dsot config` | — |
| [x] | [002-domain-model-v1.md](./002-domain-model-v1.md) | Pure Rust domain model v1 (`Artist`, `ArtistAlias`, `ReleaseGroup`, `Release`, `Recording`, `Track`, `InboxItem`, `PairedDevice`) | — |
| [x] | [003-hlc-and-cell-value.md](./003-hlc-and-cell-value.md) | `NodeId`, `Hlc` / `HlcClock` (drift guard), canonical `CellValue` codec, `SyncCell` hash | — |
| [x] | [004-sqlite-storage-and-merkle.md](./004-sqlite-storage-and-merkle.md) | `rusqlite` (`bundled`), `dsot.lock`, migrations, `sync_cells`, incremental `sync_merkle` | 003 |
| [x] | [005-table-projectors-and-fts.md](./005-table-projectors-and-fts.md) | Domain tables, selective FTS5 triggers, explicit table projectors + `reproject`, `LibraryService` | 002, 004 |
| [x] | [006-sync-protocol-v1.md](./006-sync-protocol-v1.md) | Transport-agnostic `SyncChannel` / `SyncSession` V1 (`schema_epoch` gate, Merkle diff) + schema-evolution tests | 003, 004, 005 |
| [x] | [007-iroh-transport-and-pairing.md](./007-iroh-transport-and-pairing.md) | Persistent `device.key`, `RelayMode`, `/dsot/sync/1` & `/dsot/pair/1` over Iroh + offline two-node test | 001, 006 |
| [x] | [008-cli-library-and-inbox.md](./008-cli-library-and-inbox.md) | `dsot init`, entity/inbox CRUD, FTS5 `search`, `--json` output | 001, 005, 007 |
| [x] | [009-cli-musicbrainz-import.md](./009-cli-musicbrainz-import.md) | `dsot mb search` / `import` with `Mbid` deduplication and offline fixture tests | 001, 005, 008 |
| [x] | [010-cli-device-sync-and-serve.md](./010-cli-device-sync-and-serve.md) | `dsot device`, `dsot sync`, `dsot serve`, and end-to-end two-CLI-node sync test | 007, 008 |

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

---

### Task 001 — `network.relay_enabled` setting
- **Spec said:** Relays are controlled by `network.relay_urls` only.
- **Implemented instead:** Added `network.relay_enabled` (default `true`). `false` selects `RelayMode::Disabled` and also turns off public address lookup and router port mapping.
- **Why:** The CLI end-to-end test must run the real binary fully offline, and it gives users a LAN-only mode.
- **Impact on downstream tasks:** 007 and 010 use it.

### Task 001 — Environment variables
- **Spec said:** `bakunin_config`'s environment layer merges `DSOT_*`.
- **Implemented instead:** `config/env.rs` maps each known key to its variable (`log.level` → `DSOT_LOG_LEVEL`) and feeds the result in as a memory layer. Lists are comma-separated. Unknown `DSOT_*` variables produce an `UnknownKey` warning.
- **Why:** The crate's layer is flat and cannot reach nested keys.
- **Impact on downstream tasks:** None.

### Task 003 — `chrono` not used; `cell_hash` returns `Result`
- **Spec said:** `chrono` optional; `cell_hash(&self) -> [u8; 32]`.
- **Implemented instead:** Date formatting is implemented directly; `cell_hash` returns `Result` because `NaN` cannot be encoded. `CellValue` serializes as hex of its canonical bytes, so floats are exact on the wire.
- **Impact on downstream tasks:** None.

### Task 004 — Storage details
- **Spec said:** `rusqlite` 0.32, `fs2` or std locking; one clock observation per received cell.
- **Implemented instead:** `rusqlite` 0.43 and `std::fs::File::try_lock`. The Merkle levels are root, year, month, day, hour and minute. Every received cell is checked for drift, but the clock observes only the newest one of each batch. Values over 1 MiB are rejected on write. All cells of one local write share a timestamp, so page cursors contain the full cell key.
- **Why:** One counter step per received cell would overflow the 16-bit counter on large syncs. The size limit guarantees any cell fits in a network frame.
- **Impact on downstream tasks:** 006 uses `DsotStore::apply_remote` instead of calling `HlcClock::receive` per cell.

### Task 005 — Generic library API
- **Spec said:** Per-entity methods such as `delete_artist(id)`.
- **Implemented instead:** `LibraryService` has generic `put`, `get`, `require`, `list` and `delete` over the `LibraryEntity` trait. `put` writes only changed fields. Rows whose required cells are missing or have the wrong type are not materialized. Domain tables have an extra `seq INTEGER PRIMARY KEY` as a stable FTS5 rowid. Saving a deleted entity fails with `NotFound`.
- **Why:** Eight copies of the same methods add no clarity. An FFI layer can wrap them in concrete functions.
- **Impact on downstream tasks:** 008–010 use the generic methods.

### Task 006 — Pushes are acknowledged
- **Spec said:** No message acknowledges a pushed `CellsBatch`.
- **Implemented instead:** The acceptor answers each pushed batch with an empty `CellsBatch`. A failed verification repeats the pass up to 3 times before `NotConverged`. `DsotStore::upgrade_schema` installs new tables and projectors and reprojects them.
- **Why:** Errors such as clock drift reach the sender at a defined point, and libraries that change during a session still converge.
- **Impact on downstream tasks:** None.

### Task 007 — Pairing details
- **Spec said:** Constant-time secret comparison and base64 tickets.
- **Implemented instead:** Secrets are compared through BLAKE3 hashes (constant-time equality), and tickets are `dsot1` + base64url JSON. The ticket type lives in `network/ticket.rs`. The registry is synced, so each device also receives its own entry; the CLI hides it.
- **Impact on downstream tasks:** 010 filters out the local device.

### Task 008 — `dsot init --name`
- **Spec said:** `--name` without defining where it is stored.
- **Implemented instead:** The name is written to a new config file. If the file already exists, the command fails and asks to edit it, because rewriting would lose comments (ADR 002).
- **Impact on downstream tasks:** None.

### Task 009 — Changes in the `music_brainz` crate
- **Spec said:** Only `dsot-core` and the CLI are in scope.
- **Implemented instead:** Added `barcode`, `label_info` and `release_group` to the `Release` entity. Unknown release group types now parse as `Unknown` instead of failing, and secondary types such as `DJ-mix` match the names the API uses. Import functions are free functions in `dsot_core::musicbrainz`, not `LibraryService` methods.
- **Why:** The importer needs those fields, and one unknown type made the whole response unusable.
- **Impact on downstream tasks:** None. MBIDs merged upstream update the existing entity. Two devices that import the same MBID while offline still end up with two entities; merging those is not covered by Milestone 1.

### Task 010 — Extra flags
- **Spec said:** `dsot sync [TARGET]` and `dsot serve` without flags.
- **Implemented instead:** Added `dsot sync TARGET --addr IP:PORT` and `dsot serve --invite`. `paired_devices.last_seen_ms` is stored locally on each device (not replicated in `sync_cells`) so repeated `dsot sync` runs remain 0-cell no-ops.
- **Why:** Without relays there is no address lookup, so the address must be given.
- **Impact on downstream tasks:** None.
