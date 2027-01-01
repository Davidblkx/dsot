# Milestone 17 (`m17`) — Task Index & Implementation Log

- **Parent Plan:** [Plan 017: Milestone 17 — Persistent Queues, Playlists, Auto-Advance Playback & Fast Queue Sync](../../plans/017-milestone-17-queues-and-playlists.md)
- **Relevant ADRs:**
  - [ADR 010: First-Party Persistent Queues, Playlists, and Fast Queue Sync](../../../docs/adr/010-queues-and-playlists.md)
  - [ADR 008: Audio Playback Architecture](../../../docs/adr/008-audio-playback.md)
  - [ADR 001: Sync and Schema Evolution](../../../docs/adr/001-sync-and-schema-evolution.md)
- **Notes:**
  - `work/thoughts/queues_and_playlists.md` *(deleted in Task 005)*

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
| [x] | [001-schema-config-and-crdt-sync.md](./001-schema-config-and-crdt-sync.md) | Migration `007_queues_and_playlists.sql`, `Playlist`/`PlaylistItem`/`Queue`/`QueueItem` models, fractional ordering, `[playback]` pruning config + `ConfigEditor`, 2-node CRDT sync tests | — |
| [x] | [002-core-playlists-queues-pruning-and-fast-sync.md](./002-core-playlists-queues-pruning-and-fast-sync.md) | Playlist CRUD/duplicate/search, Queue lifecycle (start, resume, enqueue, reorder, remove, destructive shuffle, loop, next/prev, sync-to-playlist, save-as-playlist, auto-pruning), fast-debounce queue sync | 001 |
| [x] | [003-cli-http-desktop-and-ffi-m17.md](./003-cli-http-desktop-and-ffi-m17.md) | CLI `dsot playlist\|queue` + `dsot play --queue/--playlist/--release`, HTTP `/api/v1/playlists*` & `/api/v1/queues*`, Desktop auto-advance + live queue reload + Tauri commands, UniFFI bindings + tests | 001, 002 |
| [x] | [004-web-desktop-player-upgrade-and-queues-ui.md](./004-web-desktop-player-upgrade-and-queues-ui.md) | Upgraded `PlayerStore` & `PlayerBar` (Next/Prev/Loop/auto-advance), **Queues** view (active queue reorder/shuffle/sync-to-playlist/save-as-playlist + cross-device history & Resume), Play/Play next/Add to queue buttons, Settings → Playback | 003 |
| [x] | [005-web-desktop-playlists-ui-and-docs.md](./005-web-desktop-playlists-ui-and-docs.md) | **Playlists** view & detail (CRUD, duplicate, reorder, Play, Add to playlist), Search playlist hits, Vitest tests, `docs/` updates, delete `work/thoughts/queues_and_playlists.md` | 003, 004 |
| [x] | [006-android-queues-playlists-auto-advance-and-auto.md](./006-android-queues-playlists-auto-advance-and-auto.md) | Android Media3 auto-advance + Next/Prev/Loop (lockscreen/headset/Android Auto), upgraded `PlayerBar`, Queues & Playlists screens, Settings → Playback, Android Auto Playlists & Queues browsing, unit tests + lint | 003 |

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

### Task 001/002 — Steps through a queue say where they start
- **Spec said:** `next_queue_item` and `previous_queue_item` go on from the active item.
- **Implemented instead:** They take a `QueueStep { from, ended }`: the item that was played, and whether it was until its end. Both skip items without a file.
- **Why:** Two calls for the same track end do not skip a track, an explicit Next leaves a track that is looped, and if the playing item was removed by another device it is neither interrupted nor is the one after it skipped.
- **Impact on downstream tasks:** 003–006 send both values.

### Task 002 — Fast queue sync follows `auto_sync_debounce_secs = 0`
- **Spec said:** Changes to queues are synced after about 500 ms.
- **Implemented instead:** They are, unless `network.auto_sync_debounce_secs` is `0`. Then they wait for the next other sync.
- **Why:** `0` is documented as "not after changes", and users who chose that do not expect any.
- **Impact on downstream tasks:** None. Documented.

### Task 002 — Details of pruning
- **Spec said:** Starting a queue deletes short ones and the oldest ones, but never live ones.
- **Implemented instead:** The queue that this device just left counts as unused, so a short one is deleted right away, unless another device started it. Only the row of the queue is soft-deleted, not its items.
- **Why:** Otherwise the last short queue would always stay. Somebody else's queue should not disappear because it was resumed here.
- **Impact on downstream tasks:** None.

### Task 003 — Names and bodies of the HTTP API
- **Spec said:** No exact format.
- **Implemented instead:** `StartQueueRequest` has `recordings`; `next` and `previous` have an optional body and answer `null` at the end.
- **Why:** The same type is used by the core, the HTTP API and the desktop app.
- **Impact on downstream tasks:** None.

### Task 003 — Automatic playback skips what cannot be played
- **Spec said:** Play the next item when a track ends.
- **Implemented instead:** If an item that came by itself cannot be played, the next one is tried, at most 5 in a row (desktop, web, CLI, Android). One that the user chose shows its error. Next at the end closes the player. The desktop snapshot also has `queue_id`, `queue_item_id` and `continues`.
- **Why:** An offline device must not stop the music, and must not be asked forever either.
- **Impact on downstream tasks:** 004 and 006 do the same.

### Task 003 — `dsot play --volume` with a queue
- **Spec said:** —
- **Implemented instead:** `--volume` was in the same argument group as the id, `--queue`, `--playlist` and `--release`. It no longer is.
- **Why:** Found by playing for real: `dsot play --playlist <ID> --volume 0` was refused. Covered by a test now.
- **Impact on downstream tasks:** None.

### Task 004 — Single files play without a queue
- **Spec said:** Playing starts a queue.
- **Implemented instead:** Choosing one of several files on the page of a recording plays just that file. Everything else starts a queue. `playback_play_recording` stays, although the interface does not use it anymore.
- **Why:** Queues contain recordings and not files.
- **Impact on downstream tasks:** None.

### Task 004/005 — One menu for the other actions
- **Spec said:** Play next, Add to queue and Add to playlist buttons on albums and tracks.
- **Implemented instead:** They are in a "…" menu.
- **Why:** Three more buttons do not fit into a row on phones.
- **Impact on downstream tasks:** 006 does the same.

### Task 006 — Android asks for each next track
- **Spec said:** Wire Next, Previous and the end of a track to the queue.
- **Implemented instead:** The player has one item at a time. `QueuePlayer` asks the library for the next one, and holds a wake lock for a moment meanwhile. Previous always goes to the previous track, and does not start the current one again first.
- **Why:** So changes of other devices count without rebuilding a playlist in the player. Previous is the same on all platforms.
- **Impact on downstream tasks:** None.

### Task 006 — Where things are on Android
- **Spec said:** Queues view or sheet; Playlists from the library switcher or navigation.
- **Implemented instead:** **Queues** is a screen that opens from the top of the library and from the player (and from the rail on wide screens). **Playlists** is a fourth tab of the library, whose tabs scroll now. Items are moved with a handle or a menu. In Android Auto, a playlist or queue plays as a whole and cannot be browsed.
- **Why:** Five destinations fit into the bar at the bottom. In a car, one touch is enough.
- **Impact on downstream tasks:** None.
