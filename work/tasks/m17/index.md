# Milestone 17 (`m17`) — Task Index & Implementation Log

- **Parent Plan:** [Plan 017: Milestone 17 — Persistent Queues, Playlists, Auto-Advance Playback & Fast Queue Sync](../../plans/017-milestone-17-queues-and-playlists.md)
- **Relevant ADRs:**
  - [ADR 010: First-Party Persistent Queues, Playlists, and Fast Queue Sync](../../../docs/adr/010-queues-and-playlists.md)
  - [ADR 008: Audio Playback Architecture](../../../docs/adr/008-audio-playback.md)
  - [ADR 001: Sync and Schema Evolution](../../../docs/adr/001-sync-and-schema-evolution.md)
- **Notes:**
  - [work/thoughts/queues_and_playlists.md](../../thoughts/queues_and_playlists.md) *(delete in Task 005 once implemented)*

---

## Instructions for Implementors

Before writing code for any task in `work/tasks/m17/`:

1. **Read context first:** Review [README.md](../../../README.md), [AGENTS.md](../../../AGENTS.md), [ADR 010](../../../docs/adr/010-queues-and-playlists.md), [Plan 017](../../plans/017-milestone-17-queues-and-playlists.md), and your specific task file.
2. **Check the Spec Changes & Deviations Log below** *before* starting.
3. **Respect core safety & hygiene invariants:**
   - **Additive schema evolution only:** `007_queues_and_playlists.sql` keeps `schema_epoch = 1`; all new synced tables project cleanly from `sync_cells`, and `active_queue_id` stays strictly device-local in `meta` (never synced).
   - **Destructive shuffle:** Always keep items `#1..#active` in place and shuffle only upcoming items `#active+1..#N` in a single transaction.
   - **Static playlists:** Editing a playlist must NEVER mutate an already-started queue; only explicit `sync_queue_to_playlist` rebuilds a queue from a playlist (keeping the currently playing recording active).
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
| [ ] | [001-schema-config-and-crdt-sync.md](./001-schema-config-and-crdt-sync.md) | Migration `007_queues_and_playlists.sql`, `Playlist`/`PlaylistItem`/`Queue`/`QueueItem` models, fractional ordering, `[playback]` pruning config + `ConfigEditor`, 2-node CRDT sync tests | — |
| [ ] | [002-core-playlists-queues-pruning-and-fast-sync.md](./002-core-playlists-queues-pruning-and-fast-sync.md) | Playlist CRUD/duplicate/search, Queue lifecycle (start, resume, enqueue, reorder, remove, destructive shuffle, loop, next/prev, sync-to-playlist, save-as-playlist, auto-pruning), fast-debounce queue sync | 001 |
| [ ] | [003-cli-http-desktop-and-ffi-m17.md](./003-cli-http-desktop-and-ffi-m17.md) | CLI `dsot playlist\|queue` + `dsot play --queue/--playlist/--release`, HTTP `/api/v1/playlists*` & `/api/v1/queues*`, Desktop auto-advance + live queue reload + Tauri commands, UniFFI bindings + tests | 001, 002 |
| [ ] | [004-web-desktop-player-upgrade-and-queues-ui.md](./004-web-desktop-player-upgrade-and-queues-ui.md) | Upgraded `PlayerStore` & `PlayerBar` (Next/Prev/Loop/auto-advance), **Queues** view (active queue reorder/shuffle/sync-to-playlist/save-as-playlist + cross-device history & Resume), Play/Play next/Add to queue buttons, Settings → Playback | 003 |
| [ ] | [005-web-desktop-playlists-ui-and-docs.md](./005-web-desktop-playlists-ui-and-docs.md) | **Playlists** view & detail (CRUD, duplicate, reorder, Play, Add to playlist), Search playlist hits, Vitest tests, `docs/` updates, delete `work/thoughts/queues_and_playlists.md` | 003, 004 |
| [ ] | [006-android-queues-playlists-auto-advance-and-auto.md](./006-android-queues-playlists-auto-advance-and-auto.md) | Android Media3 auto-advance + Next/Prev/Loop (lockscreen/headset/Android Auto), upgraded `PlayerBar`, Queues & Playlists screens, Settings → Playback, Android Auto Playlists & Queues browsing, unit tests + lint | 003 |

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
