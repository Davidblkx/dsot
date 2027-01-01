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
| [ ] | [001-schema-models-and-crdt-sync.md](./001-schema-models-and-crdt-sync.md) | Migration `006_album_model.sql`, `Composer`, `ReleaseGroupComposer`, `ReleaseGroupContributor`, `ReleaseGroupType::{Compilation,Soundtrack}`, `first_release_year`, `default_release_id`, `derived_from_release_id`, `country`, CRDT sync tests, `merge_artists` contributor migration | — |
| [ ] | [002-album-discography-composers-and-virtual-editions-core.md](./002-album-discography-composers-and-virtual-editions-core.md) | `AlbumSummary`, `artist_discography` (studio/live/EPs/compilations/appears-on), Composer CRUD + FTS search, MusicBrainz `list_group_releases` (oldest-first), `edition_candidates` / `preview_virtual_edition` / `create_virtual_edition` | 001 |
| [ ] | [003-cli-http-desktop-and-ffi-m16.md](./003-cli-http-desktop-and-ffi-m16.md) | CLI commands, HTTP `/api/v1/albums`, `/api/v1/composers*`, `/api/v1/release-groups/*`, `/api/v1/releases/{id}/virtual-edition*`, Desktop Tauri commands, and UniFFI bindings + tests | 001, 002 |
| [ ] | [004-web-desktop-library-switcher-discography-and-composers.md](./004-web-desktop-library-switcher-discography-and-composers.md) | UI terminology pass (Album / Album release), Library `Artists \| Albums \| Composers` switcher, Artist discography sections, default edition routing + Editions switcher, Composer detail + Album metadata editing | 003 |
| [ ] | [005-web-desktop-virtual-edition-ui-and-docs.md](./005-web-desktop-virtual-edition-ui-and-docs.md) | "Create edition from catalog" modal (oldest-first candidates + manual track-mapping preview + set default) + Vitest tests + `docs/` updates | 003, 004 |
| [ ] | [006-android-album-model-composers-and-virtual-editions.md](./006-android-album-model-composers-and-virtual-editions.md) | Android Library `Artists \| Albums \| Composers` switcher, Artist discography sections, Editions switcher + default edition + Android Auto default-release preference, Composers UI, Virtual Edition dialog, and unit tests + lint | 003 |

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
