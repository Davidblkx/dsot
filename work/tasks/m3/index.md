# Milestone 3 (`m3`) — Task Index & Implementation Log

- **Parent Plan:** [Plan 003: Milestone 3 — Solidifying Local File Management](../../plans/003-milestone-3-local-file-management.md)
- **Relevant ADRs:**
  - [ADR 001: Single-SQLite Storage, Cell-Level LWW Sync, and Schema Evolution](../../../docs/adr/001-sync-and-schema-evolution.md)
  - [ADR 002: Layered, Resilient Device Configuration](../../../docs/adr/002-configuration.md)
  - [ADR 004: Digital Audio Files, Storage Volumes, Health/Priority Resolution, and Pluggable Backends](../../../docs/adr/004-digital-files-and-storage-backends.md)
  - [ADR 005: Automatic Album Import, Structured File Organization, and Opt-In Tag Writing](../../../docs/adr/005-local-file-import-organization-and-tagging.md)

---

## Instructions for Implementors

Before writing code for any task in `work/tasks/m3/`:

1. **Read context first:** Review [README.md](../../../README.md), [AGENTS.md](../../../AGENTS.md), [ADR 005](../../../docs/adr/005-local-file-import-organization-and-tagging.md), and your specific task file.
2. **Check the Spec Changes & Deviations Log below** *before* starting—an earlier task may have intentionally adjusted a type signature, crate version, or helper that your task depends on.
3. **Respect task boundaries:** Stick to the files/modules listed in scope and obey the explicit non-goals.
4. **Follow TDD, core invariants, and structural guardrails:**
   - Single-SQLite ACID storage (`rusqlite` `bundled`; no `redb`). Keep `schema_epoch = 1` (migration `004_recording_artist.sql` is strictly additive).
   - **Never** mutate files inside `read_only` volumes or write tags to any volume with `no_metadata = true`.
   - **Never** couple `crates/core/src/files/importer/` directly to `music_brainz` types—depend only on `crates/core/src/catalog::CatalogProvider`.
   - Offline-testable tests (no live MusicBrainz or internet calls in `cargo test`).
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

> Tasks **001**, **003**, and **004** can be started in parallel.

| Done | Task | Summary | Depends On |
| :---: | --- | --- | --- |
| [ ] | [001-recording-artist-and-layout-enhancements.md](./001-recording-artist-and-layout-enhancements.md) | Additive `004_recording_artist.sql`, `Recording::artist_id`, `assets_of_artist`, matcher update, `{year}`/`{album_artist}`/`{disc_prefix}` | — |
| [ ] | [002-organize-managed-volumes.md](./002-organize-managed-volumes.md) | `organize_volume` (`--dry-run`, atomic moves, collisions, empty-dir pruning, `read_only` guard) | 001 |
| [ ] | [003-opt-in-tag-writing.md](./003-opt-in-tag-writing.md) | `no_metadata` config option (default `true` on S3), `lofty` atomic tag writer + BLAKE3 re-hash & location refresh | — |
| [ ] | [004-catalog-provider-and-mb-resilience.md](./004-catalog-provider-and-mb-resilience.md) | Provider-agnostic `CatalogProvider` + `CatalogRelease` DTOs, `MusicBrainzCatalogProvider`, HTTP 429/503/509 backoff & `base_url` | 001 |
| [ ] | [005-album-grouping-and-release-scoring.md](./005-album-grouping-and-release-scoring.md) | `files/importer/group.rs` (album tag → folder fallback + multi-disc merge) & `score.rs` (provider-agnostic release scoring) | 004 |
| [ ] | [006-auto-import-pipeline-and-inbox.md](./006-auto-import-pipeline-and-inbox.md) | `files/importer/pipeline.rs` (`import_directory`: copy/move, `--write-tags`, `--dry-run`, `--as-is`, `--mbid`, inbox routing/resolution) | 001, 003, 005 |
| [ ] | [007-cli-import-organize-and-write-tags.md](./007-cli-import-organize-and-write-tags.md) | `dsot file import`, `dsot file organize`, `dsot file write-tags` CLI commands (human + `--json`) + CLI tests | 002, 003, 006 |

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
