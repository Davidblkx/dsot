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
  - `work/thoughts/fix_write.md` *(deleted in Task 001, as it is fixed)*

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
| [x] | [001-acl-safe-writes-and-artist-aggregator-core.md](./001-acl-safe-writes-and-artist-aggregator-core.md) | ACL-safe `set_permissions` in `config/edit.rs` & `files/tags.rs` (delete `fix_write.md`), `ArtistSummary` with release count, `duplicate_artist_groups`, CRDT-safe `merge_artists` | — |
| [x] | [002-catalog-artist-search-and-enrichment.md](./002-catalog-artist-search-and-enrichment.md) | `CatalogProvider` artist search & lookup across MusicBrainz, Deezer, and Discogs; `App::search_catalog_artists`, `lookup_catalog_artist`, `enrich_artist` | 001 |
| [x] | [003-core-task-progress-and-cancellation.md](./003-core-task-progress-and-cancellation.md) | In-memory `TaskRegistry` in `App`, live progress + cancellation wired into Scan, Sync, Mirror, Import, and Organize | — |
| [x] | [004-cli-http-desktop-and-ffi-m14.md](./004-cli-http-desktop-and-ffi-m14.md) | CLI `dsot artist duplicates\|merge\|enrich`, HTTP `/api/v1/artists/*`, `/api/v1/catalog/artists/*`, `/api/v1/tasks*`, Desktop Tauri commands, and UniFFI bindings | 001, 002, 003 |
| [x] | [005-web-desktop-ui-fixes-grid-and-activity.md](./005-web-desktop-ui-fixes-grid-and-activity.md) | Modal height fix (#1), centered/wide-screen layout (#2), Library card grid view (#3), and header Activity/Tasks drawer with live progress & Cancel | 004 |
| [x] | [006-web-desktop-artist-aggregator-and-docs.md](./006-web-desktop-artist-aggregator-and-docs.md) | Artist Aggregator UI (suggested duplicates, manual merge, catalog enrichment preview/apply on Web/Desktop) + Vitest tests + `docs/` updates | 004, 005 |
| [x] | [007-android-grid-activity-and-artist-aggregator.md](./007-android-grid-activity-and-artist-aggregator.md) | Android Library adaptive card grid (#3), top-bar Activity/Tasks sheet with Cancel, Artist Aggregator (#4), Settings Updates check + GitHub release link | 004 |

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

### Task 001 — One transaction, and no name or id is lost
- **Spec said:** Merges go through `LibraryService::put` / `delete`; external ids move to the target.
- **Implemented instead:** `LibraryService::save` writes a `Batch` of puts and deletes in one transaction, with the same CRDT cells. If both artists have an MBID, that of the source is kept as external id `musicbrainz`. Scans and imports also find an artist by an alias or such an id.
- **Why:** A failure half-way would leave a half-merged artist. Without the lookup, the next scan would create the merged artist again.
- **Impact on downstream tasks:** 002 uses `save` for enrichment.

### Task 002 — `enrich_artist` takes the id separately and keeps old names
- **Spec said:** One request with everything.
- **Implemented instead:** `enrich_artist(id, request)`. A name that is replaced becomes an alias. Provider names are saved in lower case.
- **Why:** The id is part of the path in HTTP. Files with the old name in their tags still belong to the artist.
- **Impact on downstream tasks:** None.

### Task 003 — `Progress` instead of setters and callbacks
- **Spec said:** `TaskHandle` with setters, and callbacks that report progress.
- **Implemented instead:** Long functions got a `*_watched` variant that takes a `Progress`, which also tells when to stop. `TaskHandle` lends it. Cancelling can be awaited.
- **Why:** The file and sync modules do not know tasks. Waiting for a slow device or catalog ends at once.
- **Impact on downstream tasks:** Reports of scan, organize, import, and network sync have `stopped`.

### Task 003 — What counts as a task
- **Spec said:** Scan, sync, mirror, import, and organize are tasks.
- **Implemented instead:** Previews of organize are none. Automatic syncs that exchanged nothing and mirror runs that copied nothing without an error are forgotten. A sync that reached nobody has failed. Jobs that wait for another one say so, and can be cancelled.
- **Why:** The history would otherwise be full of runs every 15 minutes in which nothing happened.
- **Impact on downstream tasks:** None.

### Task 003 — Totals grow, and cancelled scans never prune
- **Spec said:** The total is known at the start.
- **Implemented instead:** Scans list the files of one volume at a time, so the total grows with each volume. A cancelled scan does not remove missing files from the library. Cancelling a sync drops the connection at once; what was exchanged stays.
- **Why:** A separate pass to count would read slow network folders twice. Files that were not reached yet are not missing.
- **Impact on downstream tasks:** None.

### Task 004 — The CLI only enriches if it is clear who is meant
- **Spec said:** `dsot artist enrich` searches and applies.
- **Implemented instead:** Without `--from`, exactly one result must have the same name. Otherwise it lists the candidates. `--overwrite` and `--dry-run` were added.
- **Why:** There are many artists with the same name.
- **Impact on downstream tasks:** None.

### Task 005 — Activity is asked for every 3 seconds when idle
- **Spec said:** Slower polling when nothing runs.
- **Implemented instead:** 1.5 seconds while something runs and 3 seconds otherwise, on Android 1 and 3. Hidden windows do not ask.
- **Why:** With 6 seconds, short scans never showed up in the badge.
- **Impact on downstream tasks:** 007 does the same.

### Task 006 — The preview can leave artists out
- **Spec said:** Choose the primary artist and see a preview.
- **Implemented instead:** Each artist in the dialog can also be unticked. The list of all artists shows up to 100, and the filter finds the others. Each has an **Enrich** button. The docs are one new page, `docs/guide/artists-and-activity.md`, and links from the others.
- **Why:** A suggested group can contain somebody else with a similar name.
- **Impact on downstream tasks:** 007 does the same, without the limit.

### Task 007 — The search field stays at the top
- **Spec said:** A list / grid toggle in the library.
- **Implemented instead:** It is next to the search, which does not scroll away any more. Search results are always rows. The setting is stored with the appearance.
- **Why:** The field would lose the focus when the grid is replaced by results.
- **Impact on downstream tasks:** None.

### Task 007 — Merging continues with the artist that stays
- **Spec said:** Refresh the selected artist after a merge.
- **Implemented instead:** If the artist that is open was merged into another one, that one is opened. The Android app never looks for updates by itself.
- **Why:** It would otherwise show that the artist was not found.
- **Impact on downstream tasks:** None.
