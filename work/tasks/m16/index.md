# Milestone 16 (`m16`) — Task Index & Implementation Log

- **Parent Plan:** [Plan 016: Milestone 16 — Album-First Library Model, Virtual Editions, Discography Sections & Composers](../../plans/016-milestone-16-album-first-library-model.md)
- **Relevant ADRs:**
  - [ADR 009: Album-First Library Model, Virtual Editions, and Composers](../../../docs/adr/009-album-first-library-model.md)
  - [ADR 001: Sync and Schema Evolution](../../../docs/adr/001-sync-and-schema-evolution.md)

---

## Instructions for Implementors

Before writing code for any task in `work/tasks/m16/`:

1. **Read context first:** Review [README.md](../../../README.md), [AGENTS.md](../../../AGENTS.md), [ADR 009](../../../docs/adr/009-album-first-library-model.md), [Plan 016](../../plans/016-milestone-16-album-first-library-model.md), and your specific task file.
2. **Check the Spec Changes & Deviations Log below** *before* starting.
3. **Respect core safety & hygiene invariants:**
   - **Additive schema evolution only:** `006_album_model.sql` keeps `schema_epoch = 1`; all new columns are nullable and all new tables project cleanly from `sync_cells`.
   - **Zero duplicate audio files for virtual editions:** Virtual `Release`s (`derived_from_release_id != None`) create `Track`s pointing to the **existing `Recording`s** of the source release.
   - **MusicBrainz etiquette:** All MusicBrainz HTTP requests must go through `music_brainz`'s shared rate-limited HTTP client (max 1 req/sec).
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
| [x] | [001-schema-models-and-crdt-sync.md](./001-schema-models-and-crdt-sync.md) | Migration `006_album_model.sql`, `Composer`, `ReleaseGroupComposer`, `ReleaseGroupContributor`, `ReleaseGroupType::{Compilation,Soundtrack}`, `first_release_year`, `default_release_id`, `derived_from_release_id`, `country`, CRDT sync tests, `merge_artists` contributor migration | — |
| [x] | [002-album-discography-composers-and-virtual-editions-core.md](./002-album-discography-composers-and-virtual-editions-core.md) | `AlbumSummary`, `artist_discography` (studio/live/EPs/compilations/appears-on), Composer CRUD + FTS search, MusicBrainz `list_group_releases` (oldest-first), `edition_candidates` / `preview_virtual_edition` / `create_virtual_edition` | 001 |
| [x] | [003-cli-http-desktop-and-ffi-m16.md](./003-cli-http-desktop-and-ffi-m16.md) | CLI commands, HTTP `/api/v1/albums`, `/api/v1/composers*`, `/api/v1/release-groups/*`, `/api/v1/releases/{id}/virtual-edition*`, Desktop Tauri commands, and UniFFI bindings + tests | 001, 002 |
| [x] | [004-web-desktop-library-switcher-discography-and-composers.md](./004-web-desktop-library-switcher-discography-and-composers.md) | UI terminology pass (Album / Album release), Library `Artists \| Albums \| Composers` switcher, Artist discography sections, default edition routing + Editions switcher, Composer detail + Album metadata editing | 003 |
| [x] | [005-web-desktop-virtual-edition-ui-and-docs.md](./005-web-desktop-virtual-edition-ui-and-docs.md) | "Create edition from catalog" modal (oldest-first candidates + manual track-mapping preview + set default) + Vitest tests + `docs/` updates | 003, 004 |
| [x] | [006-android-album-model-composers-and-virtual-editions.md](./006-android-album-model-composers-and-virtual-editions.md) | Android Library `Artists \| Albums \| Composers` switcher, Artist discography sections, Editions switcher + default edition + Android Auto default-release preference, Composers UI, Virtual Edition dialog, and unit tests + lint | 003 |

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

### Task 002 — Albums of unknown type are under "Albums"
- **Spec said:** Albums of type `Unknown` belong to Compilations & Soundtracks.
- **Implemented instead:** They are in the Albums section, in all clients.
- **Why:** Scanned files usually have no type, so whole libraries would have ended up under Compilations.
- **Impact on downstream tasks:** 004 and 006 just show what the core returns.

### Task 001 — `first_release_year` is only stored if a catalog knows it
- **Spec said:** Fill `first_release_year` on import.
- **Implemented instead:** It is stored from a real original date. Otherwise the earliest release date is used when reading, as `effective_year`.
- **Why:** A guess that is stored would be synced and look like a fact.
- **Impact on downstream tasks:** None.

### Task 001 — Merge report counts contributions
- **Spec said:** `merge_artists` also moves contributor links.
- **Implemented instead:** It does, and `MergeArtistsReport` has a new `contributions_moved`.
- **Why:** What a merge changes should be visible.
- **Impact on downstream tasks:** 003 and 006 pass it on.

### Task 002 — Browsing releases on MusicBrainz
- **Spec said:** `limit=50`.
- **Implemented instead:** `inc=media+labels`, `limit=100`, at most 5 pages.
- **Why:** Popular albums have more than 50 releases, and the oldest can be on a later page. Requests still go through the rate-limited client.
- **Impact on downstream tasks:** None.

### Task 002 — Where candidates come from
- **Spec said:** Use the catalogs for the releases of an album.
- **Implemented instead:** MusicBrainz is only asked for the releases of the album if it is in the configured chain. If that fails or finds nothing, the other catalogs are searched, and only similar titles are kept. Candidates have `in_library`.
- **Why:** The chain is the choice of the user, and a search also returns other albums.
- **Impact on downstream tasks:** None.

### Task 002 — Creating a virtual edition
- **Spec said:** A request that contains the source.
- **Implemented instead:** The source release is a separate argument, and the request also has `provider`, `barcode`, and the duration of each track. An edition that is already in the library, or a virtual source, is refused.
- **Why:** It matches the HTTP path, and avoids duplicates and chains of virtual editions.
- **Impact on downstream tasks:** None.

### Task 002 — Types from catalogs
- **Spec said:** —
- **Implemented instead:** MusicBrainz secondary types (live, compilation, soundtrack) and the `compile` type of Deezer map to the new types.
- **Why:** Otherwise imported albums would be in the wrong section.
- **Impact on downstream tasks:** None.

### Task 002 — Files keep the original release
- **Spec said:** —
- **Implemented instead:** Organizing and tagging use the original release, never the virtual edition.
- **Why:** One file can only have one name and one set of tags.
- **Impact on downstream tasks:** None.

### Task 003 — Small additions
- **Spec said:** —
- **Implemented instead:** `dsot album set-year --clear`; the Tauri `handler` is split into two.
- **Why:** A wrong year has to be removable; the function-length limit.
- **Impact on downstream tasks:** None.

### Task 004 — Artist page
- **Spec said:** Nothing about the release cards that showed tracks on the artist page.
- **Implemented instead:** Albums link to their edition, and `ReleaseCard.svelte` is removed. An album without releases is deleted on `/albums/{id}`. A default can also be cleared.
- **Why:** With sections and editions, expanding tracks in place was a second way to show the same page.
- **Impact on downstream tasks:** 006 does the same on Android.

### Task 006 — Form tests
- **Spec said:** —
- **Implemented instead:** The fields of the album form are tested without their dialog (`AlbumFieldsTest`).
- **Why:** Robolectric lays out text fields in dialogs forever, as already noted in `ReportFormTest`. On an emulator the dialog is idle.
- **Impact on downstream tasks:** None.
