# Backend Capabilities (`App` Facade)

Everything a DSOT user interface can do is exposed through `dsot_core::app::App` (`crates/core/src/app/`). The HTTP API (`/api/v1`), Desktop (Tauri IPC), and Android (`dsot-ffi` UniFFI) are thin adapters over this single surface.

This document catalogs all supported backend features, their inputs/outputs, side effects, and error contracts so UI flows and screens can be designed directly against what the backend provides.

---

## 1. Error Semantics (Shared Across All Frontends)

Every `DsotError` maps to a normalized `ErrorKind` (`code` + HTTP status):

| `ErrorKind` | `code` | HTTP | When UIs See It |
| --- | --- | :---: | --- |
| `InvalidInput` | `invalid_input` | `400` | Blank required field, invalid UUID/hash, malformed pairing ticket, rejected config value |
| `NotFound` | `not_found` | `404` | Unknown/deleted entity ID or unconfigured storage backend |
| `Conflict` | `conflict` (or `library_not_empty`) | `409` | Writing to a `read_only` volume, tagging a `no_metadata` asset, volume marker mismatch, pairing over a non-empty library without `replace = true`, unauthorized peer |
| `Unprocessable` | `unprocessable` | `422` | Import failure, invalid audio file, playback decoding failure, oversized value |
| `Upstream` | `upstream` | `502` | Online catalog (Deezer/MusicBrainz/Discogs), GitHub, S3, or peer network/sync error |
| `Unavailable` | `unavailable` | `503` | Networking disabled/offline, data dir locked by another process, volume unmounted, blob unreachable |
| `Internal` | `internal` | `500` | Unexpected I/O or database error |

**Special interactive error (`library_not_empty`):** Returned when calling `pair(ticket, replace: false)` on a device whose library already has data. Includes `LocalDataSummary` (`artists`, `release_groups`, `releases`, `recordings`, `inbox_items`, `paired_devices`) so the UI can show what would be overwritten and prompt for confirmation before retrying with `replace = true` (the ticket remains valid).

---

## 2. Library, Albums, Editions & Composers

### Full-Text Search
- **`search(query)`** — Runs FTS5 queries (up to 50 matches per entity type, ranked by relevance) across:
  - `artists`, `composers`, `release_groups`, `releases`, `recordings`, `tracks`, `playlists`, `inbox_items`
  - Also returns `playable_recordings: Vec<EntityId>` (recordings in the result set, or referenced by matched tracks, that have at least one `AudioAsset`).

### Artists
- **List / Detail / CRUD:**
  - `list_artist_summaries()` — All artists with their `release_count`.
  - `artist(id)` → `ArtistDetails`: artist metadata, `aliases`, `release_groups`, and pre-grouped `discography` (`ArtistDiscography` with 5 sections sorted by year & title: `albums`, `live_albums`, `eps_and_singles`, `compilations_and_soundtracks`, `appears_on`).
  - `create_artist(ArtistInput)`, `update_artist(id, ArtistPatch)`, `delete::<Artist>(id)`.
  - `add_artist_alias(artist_id, name)`.
- **Artist Deduplication & Merging:**
  - `duplicate_artist_groups()` — Detects candidate duplicate groups by normalized name/alias (ignoring case, punctuation, leading `"The"`) or shared MBID; puts the best target first.
  - `merge_artists(MergeArtistsRequest { target_id, source_ids })` — Moves release groups, recordings, aliases, external IDs, and contributor links to `target_id`; turns source names into aliases; backfills empty `sort_name`/`disambiguation`/`mbid`; tombstones source artists. **Never modifies audio files on disk.** Irreversible.
- **Artist Enrichment from Online Catalogs:**
  - `search_catalog_artists(CatalogArtistSearchRequest)` — Queries configured providers; returns both `results` and per-provider `errors` (partial failure is non-fatal).
  - `lookup_catalog_artist(provider, external_id)` — Fetches full provider metadata for a candidate artist.
  - `enrich_artist(id, EnrichArtistRequest)` — Applies selected fields (`name`, `sort_name`, `disambiguation`, `mbid`, `add_aliases`, `external_id`). When replacing `name`, the previous name is preserved as an alias.

### Albums (`ReleaseGroup`) & Editions (`Release`)
- **Albums:**
  - `list_albums()` → `Vec<AlbumSummary>` (artist name, `release_count`, `effective_release_id`, `effective_year`, `composers`).
  - `release_groups(artist_filter)` / `release_group(id)` → `ReleaseGroupDetails` (artist, editions sorted oldest-first, `effective_release_id`, `effective_year`, `composers`, `contributors`).
  - `create_release_group(ReleaseGroupInput)`, `update_release_group(id, ReleaseGroupPatch)` (title, `primary_type`, `first_release_year`, `default_release_id`), `delete::<ReleaseGroup>(id)`.
  - `set_default_release(album_id, Option<release_id>)` — Sets or clears the preferred edition.
  - `set_album_composers(album_id, Vec<composer_id>)` — Replaces all composers on the album.
  - `add_album_contributor(album_id, artist_id)` / `remove_album_contributor(album_id, artist_id)`.
- **Editions (Releases), Recordings & Tracks:**
  - `releases(ReleaseFilter { release_group, artist })` / `release(id)` → `ReleaseDetails` (release metadata, parent album & artist, `external_ids`, sibling `editions`, `derived_from` source release if virtual, `composers`, `contributors`, and `tracks: Vec<TrackDetails>` where each track includes `duration_ms`, track-specific `artist` if different from album artist, and `playable_asset_id`).
  - `create_release(ReleaseInput)`, `delete::<Release>(id)`.
  - `recording(id)` → `RecordingDetails` (recording metadata, optional `artist`, parent `releases`, `playable_asset_id`); `create_recording(RecordingInput)`, `delete::<Recording>(id)`.
  - `tracks(release_filter)`, `create_track(TrackInput)`, `delete::<Track>(id)`.
- **Virtual Editions (Alternative Tracklist Without Copying Files):**
  - `edition_candidates(release_id)` → `EditionCandidatesReport` (catalog releases for the same album, oldest first, flagging `in_library`, plus any provider `problems`).
  - `preview_virtual_edition(release_id, provider, external_id)` → `VirtualEditionPreview` (source tracks + track-by-track `TrackMatchSuggestion` with `MatchConfidence`: `exact`, `likely`, or `unmatched`).
  - `create_virtual_edition(CreateVirtualEditionRequest)` — Creates a new `Release` (`derived_from_release_id = source_release_id`) whose tracks point to the matched `recording_id`s, optionally setting it as the album's default edition. Zero disk space used.

### Composers
- `list_composers()` → `Vec<ComposerSummary>` (with album count).
- `composer(id)` → `ComposerDetails` (composer metadata + albums sorted by year).
- `create_composer(ComposerInput)`, `update_composer(id, ComposerPatch)`, `delete::<Composer>(id)`.

---

## 3. Playlists, Persistent Queues & Playback

### Playlists
- `list_playlists()` → `Vec<PlaylistSummary>` (track count + total duration).
- `playlist(id)` → `PlaylistDetails` (items with resolved title, artist, album, duration, and `playable_asset_id`).
- `create_playlist(PlaylistInput)`, `update_playlist(id, PlaylistPatch)`, `delete_playlist(id)`, `duplicate_playlist(id, optional_name)`.
- `add_to_playlist(id, recording_ids)`, `add_release_to_playlist(id, release_id)`.
- `remove_playlist_item(playlist_id, item_id)`, `reorder_playlist_item(playlist_id, item_id, new_index)`.

### Persistent Queues
Queues are synced across devices with **fast-sync (0.5 s debounce)** while each device stores its own `active_queue_id` locally in `meta`.

- **Starting & Switching:**
  - `start_queue(StartQueueRequest)` — Starts a new queue from exactly one of: `recordings`, `release_id`, `album_id`, or `playlist_id` (with optional `start_recording_id`/`start_index` and `name`). Automatically prunes old inactive queues according to `[playback]` limits.
  - `active_queue()` → `Option<QueueDetails>` (this device's current queue).
  - `list_queues()` → `Vec<QueueSummary>` (all devices' queues, most recently updated first).
  - `queue(id)` → `QueueDetails`, `resume_queue(id)` (makes `id` this device's active queue), `delete_queue(id)`.
- **Editing & Playback Progression:**
  - `enqueue_next(recording_ids)` / `enqueue_end(recording_ids)` — Appends after the current item or at the end (creates a queue if none is active).
  - `remove_queue_item(queue_id, item_id)`, `reorder_queue_item(queue_id, item_id, new_index)`.
  - `shuffle_queue(queue_id)` — One-shot shuffle of all items *after* the current item (not a toggle mode).
  - `set_queue_loop(queue_id, LoopMode)` — `off`, `queue`, or `track`.
  - `set_active_queue_item(queue_id, item_id)`.
  - `next_queue_item(queue_id, from, ended)` / `previous_queue_item(queue_id, from)` — Advances/rewinds to the next/previous item that has a playable audio asset (respecting `LoopMode`), returning `None` at the end.
- **Playlist Interop:**
  - `sync_queue_to_playlist(queue_id, playlist_id)` — Replaces queue contents with the playlist while keeping the currently playing item intact.
  - `save_queue_as_playlist(queue_id, name)` — Creates a new playlist from the queue's recordings.

### Playback Preparation
- `prepare_playback(asset_id)` / `prepare_recording_playback(recording_id)` (plus `*_watched` variants that report download progress) — Resolves the highest-priority healthy copy of the audio file (local volume → cache → Iroh peer → S3), downloads it completely into the local cache if remote, and returns `PreparedTrack` (local file path + `PlaybackTrack` metadata).
- `playback_track(asset_id)` — Returns display metadata (`PlaybackTrack`) without fetching the file.

---

## 4. Online Catalogs & Inbox

### Online Catalog Providers
- `catalog_providers()` — Lists configured providers (`deezer`, `musicbrainz`, `discogs`) in fallback order with enabled/ready status.
- `catalog_search(CatalogSearchRequest { query, artist, provider, limit })` → `CatalogSearchReport` (hits + any provider problems).
- `catalog_import(release_ref)` — Imports a release (`deezer:<id>`, `discogs:<id>`, or `musicbrainz:<uuid>`) including its artist, album, tracks, recordings, and external IDs.

### Inbox
- `inbox(status_filter: Option<InboxStatus>)` → `Vec<InboxEntry>` (includes parsed structured payload for unmatched import folders with up to 6 suggested catalog releases).
- `create_inbox_item(kind, content)` — Manual capture (`note`, `link`, `artist`, `release`, `track`, `file`).
- `resolve_inbox_item(id, target_entity_id)`, `fail_inbox_item(id)`, `reopen_inbox_item(id)`, `delete::<InboxItem>(id)`.

---

## 5. Storage, Files, Import, Organize & Mirroring

### Volumes & Health
- `storage_status()` — Lists all storage sources (built-in `default`, local volumes, `_cache`, paired peers, S3 buckets) in ascending priority order with health (`healthy`, `degraded`, `offline`), mode (`read_only` / `managed`), file counts, and pending mirror counts.

### Audio Files & Cache
- `files(FileFilter)` → `Vec<FileSummary>`; `file(id)` → `FileDetails` (codec, bitrate, sample rate, channels, duration, size, BLAKE3, pin state, and all known `FileCopy` locations).
- `fetch_file(id)` — Downloads an asset into the local cache from the best available peer or S3 bucket.
- `pin_file(id, fetch)` / `unpin_file(id)` — Protects/unprotects an asset from LRU cache pruning (optionally fetching it immediately).
- `cache_status()` → `CacheStatus` (used bytes, max bytes, file count, pinned count); `cache_prune(max_bytes_override)` → `PruneReport`.

### Long-Running File Operations (Serialized & Cancellable)
These run through `App::job` (serialized so only one heavy file job runs at a time) and register in the **Task Registry** so any UI can show progress and cancel them:

- `scan(ScanRequest)` — Read-only indexing of local volumes (probing tags with `lofty`, hashing with BLAKE3, linking to catalog). Never modifies files. Cancelled scans never remove missing files.
- `import_directory(ImportRequest)` — Groups a staging folder into albums, matches against the catalog provider chain (or `--release-id` / `--mbid` / `--as-is`), copies or moves matched files into a `managed` volume, optionally writes tags, and creates `pending` Inbox items for ambiguous/unmatched folders. Supports `dry_run`.
- `organize(OrganizeRequest)` — Renames/moves files in a `managed` volume to match its `layout` template. Supports `dry_run`.
- `mirror_status()` / `mirror_now(volume_override)` — Automatic/manual mirroring of all library audio assets to `managed` volumes/S3 buckets with `auto_mirror = true`, honoring `mirror_max_concurrent` and `mirror_max_bytes_per_sec`.

### Dangling File Cleanup
- `find_dangling_files(volume_override)` — Finds audio files on `managed` local volumes not tracked in the library.
- `delete_dangling_files(files)` — Permanently deletes the selected dangling files (skips any file that became tracked before confirmation).

---

## 6. Devices, Pairing, Sync & Background Tasks

### Devices & Sync
- `device_info()` — Local device name, Iroh `EndpointId`, and network state.
- `device_list()` / `devices()` — Local device + paired peers with `last_seen_ms`.
- `invite()` — Starts networking if needed and generates a one-time `dsot1...` pairing ticket.
- `pair(ticket, replace: bool)` — Joins the inviter's library network. Returns `library_not_empty` (`409`) with `LocalDataSummary` if the local library is non-empty and `replace` is `false`. Never deletes audio files on disk.
- `unpair(target)` — Revokes a paired device.
- `sync(target: Option<String>)` / `sync_network()` — Runs an on-demand sync with one peer or the entire network, returning `NetworkSyncReport` (`peers_synced`, `peers_unreachable`, `cells_sent`, `cells_received`, per-peer `outcomes`).
- **Automatic background sync & mirror:** When `start_network()` is active, `App` automatically runs startup sync, periodic sync (`auto_sync_interval_secs`), debounced sync after local edits (`auto_sync_debounce_secs`, or 0.5 s for queue edits), and post-sync mirroring.

### Activity / Task Registry
- `tasks()` → `Vec<TaskInfo>` — In-memory list of all currently running tasks followed by up to 20 recently finished tasks (`id`, `kind`: `sync | scan | mirror | import | organize`, `title`, `status`: `running | completed | failed | cancelled`, `completed`, `total`, `unit`, `detail`, `bytes_transferred`, `cancellable`, timestamps, `error`).
- `cancel_task(id)` — Cooperatively cancels a running task before the next file/album/peer.
- `clear_finished_tasks()` — Clears completed/failed/cancelled entries from memory.

---

## 7. Configuration, Synced Settings & Issue Reporting

### Configuration
- `config_view()` → `ConfigView`: effective `DsotConfig` (secrets redacted as `***`), validation `warnings`, `config_path`, `synced_keys`, and `env_overridden_keys`.
- `patch_config(ConfigPatch)` → `ConfigChange`:
  - Synced keys (`playback.*`, `catalog.*` except `base_url`, `musicbrainz.*`, `github.*`) are written to `library_settings` in `dsot.db` and broadcast to paired devices.
  - Device-local keys (`device.*`, `log.*`, `network.*`, `storage.*`, `http.*`, etc.) are written to `config.toml` using a comment-preserving `toml_edit` writer.
  - Returns `restart_required: bool` (changes to catalogs, storage/mirroring, GitHub, playback pruning, and auto-sync intervals apply live without restart).

### GitHub Issue Reporting
- `github_status()` → `{ configured, repo, log_file_available }`.
- `create_github_issue(IssueRequest)` — Creates a GitHub issue with client context (`platform`, `screen`, `viewport`, `client_info`) and optional redacted tail of `log.file` (last 200 lines / max 32 KiB).

---

## 8. Platform & Transport Capabilities Outside `App`

A few capabilities live in the platform adapters rather than `dsot-core::app::App`:

| Adapter | Extra Capabilities Not in `App` |
| --- | --- |
| **HTTP Server (`apps/cli/src/http/`)** | First-run password setup (`/auth/setup`), Argon2id session login/logout (`/auth/login`, `/auth/logout`), Bearer API token CRUD (`/auth/tokens`), and HTTP `Range` audio streaming (`GET /api/v1/files/{id}/stream`). |
| **CLI (`apps/cli/src/commands/`)** | `dsot play` (local `symphonia`+`cpal` playback), `dsot storage remap`, `dsot file write-tags`, `dsot file upload`, `dsot file sync-to`, `dsot file remove-copy`, `dsot config set-shared`/`unset-shared`, `dsot web install`. |
| **Desktop (`apps/desktop/src-tauri/`)** | In-process Rust audio player queue (`playback`), native OS folder pickers, GitHub release auto-updater (`updater`), and Remote Server window mode. |
| **Android (`apps/android/` + `crates/ffi/`)** | ExoPlayer background playback + notification/lock-screen controls, Media3 `MediaLibraryService` for Android Auto, SAF folder-picker copier (`FolderCopier`) for importing music, in-app log viewer/sharer, and release check via GitHub API. |
