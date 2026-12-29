# Milestone 4 (`m4`) — Task Index & Implementation Log

- **Parent Plan:** [Plan 004: Milestone 4 — Multi-Provider Catalog Support](../../plans/004-milestone-4-multi-provider-catalog.md)
- **Relevant ADRs:**
  - [ADR 001: Single-SQLite Storage, Cell-Level LWW Sync, and Schema Evolution](../../../docs/adr/001-sync-and-schema-evolution.md)
  - [ADR 002: Layered, Resilient Device Configuration](../../../docs/adr/002-configuration.md)
  - [ADR 005: Automatic Album Import, Structured File Organization, and Opt-In Tag Writing](../../../docs/adr/005-local-file-import-organization-and-tagging.md)
  - [ADR 006: Multi-Provider Catalog Orchestration and Synced External IDs](../../../docs/adr/006-multi-provider-catalog-and-external-ids.md)

---

## Instructions for Implementors

Before writing code for any task in `work/tasks/m4/`:

1. **Read context first:** Review [README.md](../../../README.md), [AGENTS.md](../../../AGENTS.md), [ADR 006](../../../docs/adr/006-multi-provider-catalog-and-external-ids.md), and your specific task file.
2. **Check the Spec Changes & Deviations Log below** *before* starting—an earlier task may have intentionally adjusted a type signature, crate version, or helper that your task depends on.
3. **Respect task boundaries:** Stick to the files/modules listed in scope and obey the explicit non-goals.
4. **Follow TDD, core invariants, and structural guardrails:**
   - Single-SQLite ACID storage (`rusqlite` `bundled`; no `redb`). Keep `schema_epoch = 1` (migration `005_external_ids.sql` is strictly additive).
   - Keep `deezer` and `discogs` inside `crates/core/src/catalog/` (do **not** spin up new workspace crates).
   - Protect `discogs.token` using `config::Secret` so it never leaks in `Debug`, logs, or `dsot config show`.
   - Offline-testable tests (use local `tokio::net::TcpListener` mock HTTP servers—no live Deezer, Discogs, or MusicBrainz calls in `cargo test`).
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

> Tasks **001** and **002** have no dependencies on each other and can be started in parallel. Tasks **003** and **004** can also run in parallel once **001** and **002** are done.

| Done | Task | Summary | Depends On |
| :---: | --- | --- | --- |
| [x] | [001-external-ids-and-catalog-persistence.md](./001-external-ids-and-catalog-persistence.md) | `EntityKind`, `ExternalId`, additive `005_external_ids.sql`, projector, `LibraryService` external-ID APIs, `save_catalog_release` dedup, M1–M3 relay test | — |
| [x] | [002-catalog-config.md](./002-catalog-config.md) | `[catalog]` config (`providers`, `deezer`, `discogs` with `Secret` token + env overrides, per-field validation, template, redaction) | — |
| [x] | [003-deezer-catalog-provider.md](./003-deezer-catalog-provider.md) | `DeezerCatalogProvider` (search, album lookup, pacing, HTTP 429/5xx & JSON quota code 4 retry) + offline mock-server tests | 001, 002 |
| [x] | [004-discogs-catalog-provider.md](./004-discogs-catalog-provider.md) | `DiscogsCatalogProvider` + `discogs_pos.rs` (auth, search, release lookup, vinyl/multi-disc position & duration parser, 429/rate-limit handling) | 001, 002 |
| [x] | [005-provider-fallback-chain-and-importer.md](./005-provider-fallback-chain-and-importer.md) | `ProviderChain`, `match_album_group_in_chain`, `--provider` / `--release-id <provider:id>` in `import_directory`, tagged inbox suggestions & auto-resolution | 003, 004 |
| [x] | [006-cli-catalog-and-multi-provider-import.md](./006-cli-catalog-and-multi-provider-import.md) | `dsot catalog {providers, search, import}`, `dsot file import --provider / --release-id` (keeping `--mbid` & `dsot mb` aliases) + offline CLI E2E tests | 005 |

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

### Task 001 — Names still match entries, within limits
- **Spec said:** Look up by MBID, then by external id, then create.
- **Implemented instead:** The matching by name of Milestone 3 stays as the last step before creating, so entries made from file tags are completed. It no longer applies if the same provider knows the entry under another id. A release known to another catalog is only reused if both have the same barcode.
- **Why:** Without it, every scanned album would be duplicated by an import; without the limits, a vinyl edition would be merged into a digital one.
- **Impact on downstream tasks:** None.

### Task 001 — `MbidEntity::KIND`
- **Spec said:** A generic `find_by_external_id<E>`.
- **Implemented instead:** `E` is any `MbidEntity`, which now names its `EntityKind`.
- **Why:** One trait for catalog entities is enough.
- **Impact on downstream tasks:** None.

### Task 002 — No known provider
- **Spec said:** Unknown names are skipped.
- **Implemented instead:** If a list has only unknown names, the default order is kept. An empty list stays empty.
- **Why:** ADR 002: a bad value falls back to its default.
- **Impact on downstream tasks:** None.

### Task 003 — Tracks come from `/album/{id}/tracks`
- **Spec said:** Read the tracks embedded in `/album/{id}`.
- **Implemented instead:** Embedded tracks are only used if all of them are there with a position. Otherwise `/album/{id}/tracks` is read, page by page.
- **Why:** Checked against the real API: the album has at most 25 tracks and neither disc, position nor ISRC.
- **Impact on downstream tasks:** Mock servers can embed complete tracks to save a request.

### Task 003 — Second search and English names
- **Spec said:** One search with `artist:"…" album:"…"`.
- **Implemented instead:** If that finds nothing, the plain words are searched. Requests ask for English.
- **Why:** Also seen in the real API: names in quotes must match to the letter, and "Various Artists" is translated by the location of the user.
- **Impact on downstream tasks:** None.

### Task 004 — Index tracks keep their parts
- **Spec said:** Skip `index` rows.
- **Implemented instead:** The row itself is skipped, but its `sub_tracks` are used. If they are parts of one track (`B1a`, `B1b`), the row is that track.
- **Why:** Skipping both would lose tracks.
- **Impact on downstream tasks:** None.

### Task 004 — Media of different kinds
- **Spec said:** Not specified.
- **Implemented instead:** A CD with a DVD gets discs 1 and 2 in the order of the list. "Various" becomes "Various Artists". Lookups need a token, too, as Discogs refuses them without.
- **Why:** `CD-1` and `DVD-1` would get the same place.
- **Impact on downstream tasks:** None.

### Task 004 — User-Agent
- **Spec said:** The project URL or the configured contact.
- **Implemented instead:** Always the project URL.
- **Why:** `musicbrainz.contact` may be an e-mail address given for MusicBrainz only.
- **Impact on downstream tasks:** None.

### Task 005 — Errors are reported without candidates
- **Spec said:** `ProviderError` if every provider failed without candidates.
- **Implemented instead:** Also if only some failed and the others found nothing.
- **Why:** "No release found" would be wrong when one could not be asked.
- **Impact on downstream tasks:** None.

### Task 005 — Named catalogs outside the chain
- **Spec said:** `get(name)` of the chain.
- **Implemented instead:** A catalog that is not in `catalog.providers` can still be named with `--provider`, `--release-id` or `--mbid`, unless it is disabled. The inbox suggests up to 6 releases, at most 3 per catalog.
- **Why:** `--mbid` must keep working for users who removed MusicBrainz from automatic matching.
- **Impact on downstream tasks:** None.
