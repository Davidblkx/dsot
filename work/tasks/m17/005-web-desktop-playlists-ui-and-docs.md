# Task 005: Web & Desktop Playlists UI, Search Integration, Docs & Cleanup (`apps/web`, `docs/`)

- **Index:** [work/tasks/m17/index.md](./index.md)
- **Parent Plan:** [Plan 017](../../plans/017-milestone-17-queues-and-playlists.md)
- **ADR:** [ADR 010: First-Party Persistent Queues, Playlists, and Fast Queue Sync](../../../docs/adr/010-queues-and-playlists.md)
- **Depends On:** [Task 003](./003-cli-http-desktop-and-ffi-m17.md), [Task 004](./004-web-desktop-player-upgrade-and-queues-ui.md)

## Scope

### In Scope
1. **Playlists Views (`apps/web/src/routes/PlaylistsView.svelte` *(new)*, `PlaylistDetailView.svelte` *(new)*, `AppShell.svelte`, `App.svelte`):**
   - Add **Playlists** to `AppShell.svelte` navigation (`/playlists` and `/playlists/{id}`).
   - **PlaylistsView:** Lists all playlists (name, track count, total duration) with **New playlist**, **Play** (starts a new queue), **Duplicate**, and **Delete**.
   - **PlaylistDetailView:** Shows playlist name/description (editable), **Play playlist** (starts a new queue — clearly static snapshot), **Duplicate**, **Delete**, and ordered track list with click-to-play (starts queue from that track), move up / move down reorder, and remove item.
   - **Add to playlist** picker modal (`AddToPlaylistModal.svelte`) wired onto Albums/Releases (`ReleaseView.svelte`), Tracks (`TrackList.svelte`), and Recordings (`RecordingView.svelte`) — allows adding to an existing playlist or creating a new playlist on the fly.
2. **Search Integration (`apps/web/src/routes/SearchView.svelte`):**
   - Display matching **Playlists** alongside Artists, Albums, Composers, and Recordings.
3. **Vitest Tests (`apps/web/tests/`):**
   - Cover playlist CRUD, duplicate, reorder, remove, Add to playlist from a release/track, Play playlist starting a queue, and Search playlist hits.
4. **Documentation & Cleanup (`docs/`, `work/thoughts/`):**
   - Update `docs/guide/playback.md` (document Queues, Queue History & cross-device Resume, Destructive Shuffle, Sync to Playlist, Save as Playlist, Playlists, Auto-Pruning, and Fast Queue Sync).
   - Update `docs/reference/cli.md` (`dsot playlist`, `dsot queue`, `dsot play --queue/--playlist/--release`), `docs/reference/configuration.md` (`[playback]` section & env vars), and `docs/reference/http-api.md` (all `/api/v1/playlists*` and `/api/v1/queues*` endpoints).
   - Delete `work/thoughts/queues_and_playlists.md` once implemented.

### Non-Goals
- Android UI changes (Task 006).

## Acceptance Criteria & Edge Cases
- Editing a playlist after starting a queue from it leaves the queue untouched (until the user explicitly triggers Sync to playlist).
- All relative Markdown links across `docs/` resolve cleanly; `work/thoughts/queues_and_playlists.md` is deleted.
- `svelte-check`, `prettier --check`, `vitest run`, and `vite build` pass with zero warnings.

## Verification Commands
```bash
npm --prefix apps/web run check
npm --prefix apps/web run test
npm --prefix apps/web run build
```
