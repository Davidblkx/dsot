# Milestone 14 (`m14`) — Task Index & Implementation Log

- **Parent Plan:** [Plan 014: Milestone 14 — Artist Aggregator, Activity & Task Progress, Library Polish, and ACL-Safe Saves](../../plans/014-milestone-14-artist-aggregator-library-polish.md)
- **Relevant ADRs:**
  - [ADR 001: Sync and Schema Evolution](../../../docs/adr/001-sync-and-schema-evolution.md)
  - [ADR 006: Multi-Provider Catalog and External IDs](../../../docs/adr/006-multi-provider-catalog-and-external-ids.md)
- **GitHub Issues & Notes:**
  - [#1 — Report screen size](https://github.com/Davidblkx/dsot/issues/1)
  - [#2 — Library wide screen](https://github.com/Davidblkx/dsot/issues/2)
  - [#3 — Card view in Library](https://github.com/Davidblkx/dsot/issues/3)
  - [#4 — Artist aggregator](https://github.com/Davidblkx/dsot/issues/4)
  - [work/thoughts/fix_write.md](../../thoughts/fix_write.md) *(delete in Task 001 once fixed)*

---

## Instructions for Implementors

Before writing code for any task in `work/tasks/m14/`:

1. **Read context first:** Review [README.md](../../../README.md), [AGENTS.md](../../../AGENTS.md), [Plan 014](../../plans/014-milestone-14-artist-aggregator-library-polish.md), and your specific task file.
2. **Check the Spec Changes & Deviations Log below** *before* starting.
3. **Respect core safety & hygiene invariants:**
   - **Zero SQLite schema migrations** (`schema_epoch` stays `1`). All artist merges must go through `LibraryService::put` / `delete` so CRDT cells sync cleanly across paired devices.
   - **Never modify or delete audio files on disk during an artist merge.**
   - **Never hold the SQLite lock during network/file I/O** (catalog lookups, scans, syncs, mirrors).
   - **MusicBrainz etiquette:** All MusicBrainz HTTP requests must go through `music_brainz`'s shared rate-limited HTTP client (max 1 req/sec).
   - **Code hygiene limits:** ≤ 300 non-test lines / ≤ 500 total lines per `.rs` file under `crates/*/src` and `apps/*/src`, ≤ 80 lines per function, cognitive complexity ≤ 15, ≤ 6 args, zero `.unwrap()`/`.expect()`/`panic!()` in prod code.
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
| [ ] | [001-acl-safe-writes-and-artist-aggregator-core.md](./001-acl-safe-writes-and-artist-aggregator-core.md) | ACL-safe `set_permissions` in `config/edit.rs` & `files/tags.rs` (delete `fix_write.md`), `ArtistSummary` with release count, `duplicate_artist_groups`, CRDT-safe `merge_artists` | — |
| [ ] | [002-catalog-artist-search-and-enrichment.md](./002-catalog-artist-search-and-enrichment.md) | `CatalogProvider` artist search & lookup across MusicBrainz, Deezer, and Discogs; `App::search_catalog_artists`, `lookup_catalog_artist`, `enrich_artist` | 001 |
| [ ] | [003-core-task-progress-and-cancellation.md](./003-core-task-progress-and-cancellation.md) | In-memory `TaskRegistry` in `App`, live progress + cancellation wired into Scan, Sync, Mirror, Import, and Organize | — |
| [ ] | [004-cli-http-desktop-and-ffi-m14.md](./004-cli-http-desktop-and-ffi-m14.md) | CLI `dsot artist duplicates\|merge\|enrich`, HTTP `/api/v1/artists/*`, `/api/v1/catalog/artists/*`, `/api/v1/tasks*`, Desktop Tauri commands, and UniFFI bindings | 001, 002, 003 |
| [ ] | [005-web-desktop-ui-fixes-grid-and-activity.md](./005-web-desktop-ui-fixes-grid-and-activity.md) | Modal height fix (#1), centered/wide-screen layout (#2), Library card grid view (#3), and header Activity/Tasks drawer with live progress & Cancel | 004 |
| [ ] | [006-web-desktop-artist-aggregator-and-docs.md](./006-web-desktop-artist-aggregator-and-docs.md) | Artist Aggregator UI (suggested duplicates, manual merge, catalog enrichment preview/apply on Web/Desktop) + Vitest tests + `docs/` updates | 004, 005 |
| [ ] | [007-android-grid-activity-and-artist-aggregator.md](./007-android-grid-activity-and-artist-aggregator.md) | Android Library adaptive card grid (#3), top-bar Activity/Tasks sheet with Cancel, Artist Aggregator (#4), Settings Updates check + GitHub release link | 004 |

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
