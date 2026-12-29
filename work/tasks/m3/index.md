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
| [x] | [001-recording-artist-and-layout-enhancements.md](./001-recording-artist-and-layout-enhancements.md) | Additive `004_recording_artist.sql`, `Recording::artist_id`, `assets_of_artist`, matcher update, `{year}`/`{album_artist}`/`{disc_prefix}` | — |
| [x] | [002-organize-managed-volumes.md](./002-organize-managed-volumes.md) | `organize_volume` (`--dry-run`, atomic moves, collisions, empty-dir pruning, `read_only` guard) | 001 |
| [x] | [003-opt-in-tag-writing.md](./003-opt-in-tag-writing.md) | `no_metadata` config option (default `true` on S3), `lofty` atomic tag writer + BLAKE3 re-hash & location refresh | — |
| [x] | [004-catalog-provider-and-mb-resilience.md](./004-catalog-provider-and-mb-resilience.md) | Provider-agnostic `CatalogProvider` + `CatalogRelease` DTOs, `MusicBrainzCatalogProvider`, HTTP 429/503/509 backoff & `base_url` | 001 |
| [x] | [005-album-grouping-and-release-scoring.md](./005-album-grouping-and-release-scoring.md) | `files/importer/group.rs` (album tag → folder fallback + multi-disc merge) & `score.rs` (provider-agnostic release scoring) | 004 |
| [x] | [006-auto-import-pipeline-and-inbox.md](./006-auto-import-pipeline-and-inbox.md) | `files/importer/pipeline.rs` (`import_directory`: copy/move, `--write-tags`, `--dry-run`, `--as-is`, `--mbid`, inbox routing/resolution) | 001, 003, 005 |
| [x] | [007-cli-import-organize-and-write-tags.md](./007-cli-import-organize-and-write-tags.md) | `dsot file import`, `dsot file organize`, `dsot file write-tags` CLI commands (human + `--json`) + CLI tests | 002, 003, 006 |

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

### Task 001 — Album tracks also get an artist
- **Spec said:** The matcher sets `recording.artist_id` for files without an album.
- **Implemented instead:** It is also set for album tracks whose artist tag names the artist of the album. Guests and artists of compilation tracks stay unset. Recordings indexed before M3 are not changed.
- **Why:** Otherwise, renaming an artist would update the album artist tag of a file but leave the old name in its artist tag.
- **Impact on downstream tasks:** None.

### Task 002 — Files stay when the catalog is not certain
- **Spec said:** `organize` moves files to the path of their metadata.
- **Implemented instead:** Files not linked to a recording stay where they are. For a recording on several releases, a file stays if its place fits any of them; otherwise the release that most files of its folder belong to is used.
- **Why:** Moving them back and forth or into a folder of unknowns would be worse than leaving them.
- **Impact on downstream tasks:** None.

### Task 003 — Old copies become an asset of their own
- **Spec said:** Writing tags moves the `AudioAsset` to the new hash.
- **Implemented instead:** If other volumes, peers or a cloud storage still hold the old content, it stays known: files and peers get a separate asset of the same recording, and `sync-to --delete` replaces old cloud copies once the new version is there.
- **Why:** A copy with other content must not be offered under the new hash, and must not get lost either.
- **Impact on downstream tasks:** None.

### Task 003 — More outcomes and options
- **Spec said:** Updated, unchanged and skipped by `no_metadata`.
- **Implemented instead:** Also `SkippedNotLocal` and `SkippedUnidentified`; `TagWriteOptions.release` selects the release to take album tags from. An artist tag is kept if the recording has no `artist_id`. ID3v2 tags are saved as v2.4.
- **Why:** The catalog has no guest credits, so replacing such an artist tag would lose information.
- **Impact on downstream tasks:** 007 prints all of them.

### Task 004 — Artist of a recording in the DTO
- **Spec said:** `CatalogRecording` without an artist.
- **Implemented instead:** `CatalogRecording.artist: Option<CatalogArtist>`, the first credited artist.
- **Why:** Tracks of compilations need their own artist.
- **Impact on downstream tasks:** None.

### Task 004 — Request timeout and pacing
- **Spec said:** Retries with backoff at 1 request per second.
- **Implemented instead:** Requests are 1.1 seconds apart and time out after 30 seconds; a `Retry-After` is followed up to 30 seconds.
- **Why:** A server that stops answering must not block an import forever.
- **Impact on downstream tasks:** None.

### Task 005 — Grouping without an album artist
- **Spec said:** Group by (album artist or artist, album).
- **Implemented instead:** Files of one folder with the same album and no album artist are also joined if their track numbers do not collide. Copies of an album in two folders are kept apart.
- **Why:** Guests and compilations would otherwise be split into many albums.
- **Impact on downstream tasks:** None.

### Task 005 — Pressings of the same album do not compete
- **Spec said:** A runner-up within 0.05 makes a match `Ambiguous`.
- **Implemented instead:** Close candidates with the same release group, artist and track list are pressings of one album. The one whose barcode or date is in the file tags is chosen, else the earliest of the (up to 5) candidates looked up. Close candidates that are different albums are still `Ambiguous`.
- **Why:** Decided by the user after the milestone: most popular albums have many pressings and would all end up in the inbox.
- **Impact on downstream tasks:** None.

### Task 005 — Failed lookups
- **Spec said:** A provider error is reported.
- **Implemented instead:** Any failed candidate lookup sends the album to the inbox, except for a release id embedded in the files, which may be outdated.
- **Why:** With a candidate missing, a wrong release could look like the only choice.
- **Impact on downstream tasks:** None.

### Task 006 — Identity of inbox entries
- **Spec said:** One entry per normalized `source_dir`.
- **Implemented instead:** One per album name and folder.
- **Why:** A folder can contain several albums.
- **Impact on downstream tasks:** None.

### Task 006 — Refused sources
- **Spec said:** Not specified.
- **Implemented instead:** Importing from inside the target volume is refused, as is `--move` from a folder that is in, or contains, a read-only volume. A target volume inside the source folder is skipped.
- **Why:** Read-only volumes must never change, and a volume must not be imported into itself.
- **Impact on downstream tasks:** None.

### Task 006 — Files that are already present
- **Spec said:** Skip copying.
- **Implemented instead:** They keep the tags they have, also with `--write-tags`. With `--move`, the copy in the volume is read and verified before the original is deleted.
- **Why:** `file write-tags` is there for files already in a volume.
- **Impact on downstream tasks:** None.
