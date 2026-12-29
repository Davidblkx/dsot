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
| [ ] | [001-device-config.md](./001-device-config.md) | `dsot-core::config` (`bakunin_config`, per-field resilience, `relay_urls`) & `dsot config` | — |
| [ ] | [002-domain-model-v1.md](./002-domain-model-v1.md) | Pure Rust domain model v1 (`Artist`, `ArtistAlias`, `ReleaseGroup`, `Release`, `Recording`, `Track`, `InboxItem`, `PairedDevice`) | — |
| [ ] | [003-hlc-and-cell-value.md](./003-hlc-and-cell-value.md) | `NodeId`, `Hlc` / `HlcClock` (drift guard), canonical `CellValue` codec, `SyncCell` hash | — |
| [ ] | [004-sqlite-storage-and-merkle.md](./004-sqlite-storage-and-merkle.md) | `rusqlite` (`bundled`), `dsot.lock`, migrations, `sync_cells`, incremental `sync_merkle` | 003 |
| [ ] | [005-table-projectors-and-fts.md](./005-table-projectors-and-fts.md) | Domain tables, selective FTS5 triggers, explicit table projectors + `reproject`, `LibraryService` | 002, 004 |
| [ ] | [006-sync-protocol-v1.md](./006-sync-protocol-v1.md) | Transport-agnostic `SyncChannel` / `SyncSession` V1 (`schema_epoch` gate, Merkle diff) + schema-evolution tests | 003, 004, 005 |
| [ ] | [007-iroh-transport-and-pairing.md](./007-iroh-transport-and-pairing.md) | Persistent `device.key`, `RelayMode`, `/dsot/sync/1` & `/dsot/pair/1` over Iroh + offline two-node test | 001, 006 |
| [ ] | [008-cli-library-and-inbox.md](./008-cli-library-and-inbox.md) | `dsot init`, entity/inbox CRUD, FTS5 `search`, `--json` output | 001, 005, 007 |
| [ ] | [009-cli-musicbrainz-import.md](./009-cli-musicbrainz-import.md) | `dsot mb search` / `import` with `Mbid` deduplication and offline fixture tests | 001, 005, 008 |
| [ ] | [010-cli-device-sync-and-serve.md](./010-cli-device-sync-and-serve.md) | `dsot device`, `dsot sync`, `dsot serve`, and end-to-end two-CLI-node sync test | 007, 008 |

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

*(No deviations recorded yet.)*
