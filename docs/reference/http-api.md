# HTTP API & Authentication

When started with `dsot serve --http` (or `http.enabled = true`), DSOT serves a versioned JSON REST API under `/api/v1` alongside the static Web UI at `/`.

## Authentication Model

All HTTP authentication data is **strictly device-local** and **never stored in `dsot.db` (SQLite)**:

- Passwords (Argon2id PHC hashes) and API tokens (BLAKE3 hashes) live in `<data_dir>/http_auth.json` (`0600` permissions, locked across processes via `http_auth.lock`).
- Browser sessions (`dsot_session` cookie: `HttpOnly; SameSite=Strict`, plus `Secure` when `http.secure_cookies = true`) are kept in memory only with a 7-day sliding TTL. Changing the password immediately invalidates all sessions.
- **First-run Setup Mode:** When `http.auth_required = true` and no password or tokens exist yet, `GET /api/v1/health` reports `"setup_required": true`. All private `/api/v1/*` routes return `401` until `POST /api/v1/auth/setup` sets the initial password (min 8 chars). Once set, `/api/v1/auth/setup` permanently returns `409 Conflict`.
- **Scripts & Automation:** Pass `Authorization: Bearer dsot_tok_<...>` created via `dsot http token create <NAME>` or `POST /api/v1/auth/tokens`.

## Error Format

Every error returns a consistent JSON envelope:

```json
{
  "error": {
    "code": "not_found",
    "message": "human-readable description"
  }
}
```

## Endpoints (`/api/v1`)

### Health & Authentication

| Method & Path | Auth | Description |
| --- | :---: | --- |
| `GET /api/v1/health` | Public | Server status, versions, `device_name`, `auth_required`, `setup_required`, `authenticated` |
| `POST /api/v1/auth/setup` | Public* | First-run password creation (`{ "password": "..." }`); returns `409` once configured |
| `POST /api/v1/auth/login` | Public | Password login; sets `dsot_session` cookie |
| `POST /api/v1/auth/logout` | Required | Revokes current session and clears cookie |
| `GET /api/v1/auth/me` | Required | Verify current auth state |
| `GET /api/v1/auth/tokens` | Required | List API tokens (id, name, timestamps — never hashes) |
| `POST /api/v1/auth/tokens` | Required | Create a new API token (`{ "name": "..." }`); returns raw token once |
| `DELETE /api/v1/auth/tokens/{id}` | Required | Revoke an API token |

### Library & Search

| Method & Path | Description |
| --- | --- |
| `GET /api/v1/search?q=...` | Full-text FTS5 search across the catalog; `playable_recordings` are the ids of the recordings, found or on a found track, that have an audio file |
| `GET`, `POST /api/v1/artists` | List (each with its `release_count`) / create artists |
| `GET /api/v1/artists/duplicates` | Groups of artists that may be the same: `[{ "key": "...", "artists": [...] }]`, the most likely one to stay first |
| `POST /api/v1/artists/merge` | Turn artists into one (`{ "target_id": "...", "source_ids": ["..."] }`); audio files are not modified |
| `POST /api/v1/artists/{id}/enrich` | Change an artist and remember where the data is from: `name`, `sort_name`, `disambiguation`, `mbid`, `add_aliases`, `external_id` (`{ "provider": "deezer", "external_id": "115" }`), all optional |
| `GET`, `PATCH`, `DELETE /api/v1/artists/{id}` | Read / update / delete an artist |
| `POST /api/v1/artists/{id}/aliases` | Add an alias to an artist |
| `GET /api/v1/albums` | All albums, each with its artist, `effective_year`, `release_count`, `effective_release_id` (the default or only release, or `null`), and composers |
| `GET`, `POST /api/v1/composers` | List (each with its number of albums) / create composers (`name`, optional `sort_name`, `disambiguation`, `mbid`) |
| `GET`, `PATCH`, `DELETE /api/v1/composers/{id}` | Read (with albums) / update / delete a composer |
| `GET`, `POST /api/v1/release-groups` | List / create release groups |
| `GET`, `PATCH`, `DELETE /api/v1/release-groups/{id}` | Read (with releases, composers, and contributors) / update / delete a release group. `PATCH` takes `title`, `primary_type`, `first_release_year`, and `default_release_id`, all optional; `null` clears the last two |
| `PUT /api/v1/release-groups/{id}/composers` | Replace the composers (`{ "composer_ids": ["..."] }`) |
| `POST /api/v1/release-groups/{id}/contributors` | Add a contributing artist (`{ "artist_id": "..." }`) |
| `DELETE /api/v1/release-groups/{id}/contributors/{artist_id}` | Remove a contributing artist |
| `GET`, `POST /api/v1/releases` | List / create releases |
| `GET`, `DELETE /api/v1/releases/{id}` | Read (with tracks) / delete a release. `playable_asset_id` of a track is its best audio file, or `null` |
| `GET /api/v1/releases/{id}/edition-candidates` | Other releases of the same album in the catalogs, the oldest first; `problems` are the providers that did not answer |
| `POST /api/v1/releases/{id}/virtual-edition/preview` | Which recording each track of a catalog release would play (`{ "provider": "deezer", "external_id": "..." }`) |
| `POST /api/v1/releases/{id}/virtual-edition` | Create a virtual edition from a preview |
| `GET`, `POST /api/v1/recordings` | List / create recordings |
| `GET`, `DELETE /api/v1/recordings/{id}` | Read / delete a recording. `playable_asset_id` is its best audio file, or `null` |
| `GET`, `POST /api/v1/tracks` | List / create tracks |
| `DELETE /api/v1/tracks/{id}` | Delete a track |

### Playlists & Queues

Playlists and queues are answered with their `items`, each with its own `id`, its `recording_id`, and what is shown about it. `playable_asset_id` is its best audio file, or `null`. See [Playing Music](../guide/playback.md#queues) for what the actions do.

| Method & Path | Description |
| --- | --- |
| `GET`, `POST /api/v1/playlists` | List (each with its number of tracks and length) / create playlists (`name`, optional `description` and `recording_ids`) |
| `GET`, `PATCH`, `DELETE /api/v1/playlists/{id}` | Read / update (`name`, `description`) / delete a playlist |
| `POST /api/v1/playlists/{id}/duplicate` | Copy a playlist (`{}` or `{ "name": "..." }`) |
| `POST /api/v1/playlists/{id}/items` | Append tracks: either `recording_ids` or `release_id` |
| `DELETE /api/v1/playlists/{id}/items/{item_id}` | Remove an item |
| `POST /api/v1/playlists/{id}/reorder` | Move an item (`{ "item_id": "...", "new_index": 0 }`) |
| `GET /api/v1/queues` | The queues of all devices, the one changed last first |
| `GET /api/v1/queues/active` | The queue that the server uses, or `null`. All browsers share it |
| `POST /api/v1/queues/start` | Start a queue with exactly one of `recordings` (ids), `release_id`, `album_id`, and `playlist_id`. Optional: `start_recording_id` or `start_index`, and `name` |
| `POST /api/v1/queues/enqueue` | Add `recording_ids` to the active queue, after the current track with `"next": true`, else at the end. Starts a queue if there is none |
| `GET`, `DELETE /api/v1/queues/{id}` | Read / delete a queue |
| `POST /api/v1/queues/{id}/resume` | Make a queue the active one |
| `POST /api/v1/queues/{id}/shuffle` | Put everything after the current item in a random order |
| `PUT /api/v1/queues/{id}/loop` | `{ "mode": "off" }`, `"queue"`, or `"track"` |
| `PUT /api/v1/queues/{id}/active-item` | Choose the current item (`{ "item_id": "..." }`) |
| `POST /api/v1/queues/{id}/next`, `.../previous` | Go to the next or previous item that has a file, and answer with it, or with `null` at the end. Optional body: `from`, the item that was played, and `ended`, `true` if it was played until its end |
| `DELETE /api/v1/queues/{id}/items/{item_id}` | Remove an item |
| `POST /api/v1/queues/{id}/reorder` | Move an item (`{ "item_id": "...", "new_index": 0 }`) |
| `POST /api/v1/queues/{id}/sync-playlist` | Replace everything but the current item by a playlist (`{ "playlist_id": "..." }`) |
| `POST /api/v1/queues/{id}/save-playlist` | Create a playlist from a queue (`{ "name": "..." }`) |

### Online Catalogs & Inbox

| Method & Path | Description |
| --- | --- |
| `GET /api/v1/catalog/providers` | Configured providers and readiness |
| `GET /api/v1/catalog/search?q=...&artist=...&provider=...` | Search releases across providers |
| `GET /api/v1/catalog/artists/search?q=...&provider=...&limit=...` | Search artists; `results` are what was found, and `errors` the providers that did not answer |
| `GET /api/v1/catalog/artists/{provider}/{external_id}` | Everything a provider knows about an artist |
| `POST /api/v1/catalog/import` | Import a release (`{ "release_ref": "deezer:302127" }`) |
| `GET`, `POST /api/v1/inbox` | List (optional `?status=`) / create inbox items |
| `POST /api/v1/inbox/{id}/resolve` | Resolve an inbox item |
| `POST /api/v1/inbox/{id}/fail` | Mark an inbox item failed |
| `POST /api/v1/inbox/{id}/reopen` | Reopen an inbox item |
| `DELETE /api/v1/inbox/{id}` | Delete an inbox item |

### Storage, Files, Devices & Configuration

| Method & Path | Description |
| --- | --- |
| `GET /api/v1/storage/status` | Storage volumes, health, priorities, and file counts |
| `POST /api/v1/storage/scan` | Scan local volumes |
| `POST /api/v1/storage/organize` | Organize a managed volume (`dry_run` supported) |
| `GET /api/v1/storage/mirror/status` | State of [mirroring](../guide/storage.md#automatic-nas--archive-mirroring): `enabled_volumes`, `active`, `current_volume`, `completed`, `pending`, `failed_peers`, `errors`, `bytes_transferred`, `last_run_ms` |
| `POST /api/v1/storage/mirror` | Fill a managed storage (`{ "volume": "..." }`), or all with `auto_mirror` if it is missing or `null`. Answers when the run is done, which can take hours; it goes on if you disconnect |
| `GET /api/v1/storage/dangling?volume=` | Audio files in managed local volumes that are not in the library (`volume` is optional) |
| `POST /api/v1/storage/dangling/delete` | Delete such files (`{ "files": [{ "volume": "...", "relative_path": "..." }] }`) |
| `GET /api/v1/files`, `GET /api/v1/files/{id}` | List / inspect indexed audio files |
| `GET /api/v1/files/{id}/stream` | The audio itself, for players. Downloads it from another device or the cloud first if needed. Supports one `Range` (`206`, or `416` outside of the file) and `HEAD`; the session cookie is enough, so an `<audio>` element can use it |
| `POST /api/v1/files/import` | Import an album folder |
| `POST`, `DELETE /api/v1/files/{id}/pin` | Pin / unpin an asset in local cache |
| `GET /api/v1/files/cache`, `POST /api/v1/files/cache/prune` | Cache stats and pruning |
| `GET /api/v1/devices` | Local device info and paired devices |
| `POST /api/v1/devices/invite` | Generate a one-time pairing ticket |
| `POST /api/v1/devices/pair` | Join the library of another device (`{ "ticket": "dsot1...", "replace": false }`), see below |
| `DELETE /api/v1/devices/{id}` | Unpair a device |
| `POST /api/v1/sync` | Sync with one device or the whole network (`{ "target": null \| "..." }`); returns `peers_synced`, `peers_unreachable`, `cells_sent`, `cells_received`, and the `outcomes` per device |
| `GET /api/v1/config` | The configuration in use (`config`, secrets are `***`), `warnings`, `config_path`, the settings that your devices share at the moment (`synced_keys`), and those that could be shared but have an environment variable here (`env_overridden_keys`) |
| `PATCH /api/v1/config` | Apply a `ConfigPatch`: [synced settings](./configuration.md#synced-settings) go to the library, and others to `config.toml`, which keeps its comments. Nothing changes if a value is not valid. The answer adds `restart_required` |

If this device already has a library, pairing without `"replace": true` changes nothing and answers `409`. The ticket stays valid:

```json
{
  "error": {
    "code": "library_not_empty",
    "message": "...",
    "details": {
      "artists": 2, "release_groups": 3, "releases": 3, "recordings": 31,
      "inbox_items": 1, "paired_devices": 0
    }
  }
}
```

### Tasks

| Method & Path | Description |
| --- | --- |
| `GET /api/v1/tasks` | Running [tasks](../guide/artists-and-activity.md#activity), then the finished ones since the start: `id`, `kind` (`sync`, `scan`, `mirror`, `import`, `organize`), `title`, `status` (`running`, `completed`, `failed`, `cancelled`), `completed`, `total` (`null` if not known), `unit`, `detail`, `bytes_transferred`, `cancellable`, `started_at_ms`, `finished_at_ms`, `error` |
| `POST /api/v1/tasks/{id}/cancel` | Stop a task; answers `{ "cancelled": false }` if it is not running any more |
| `POST /api/v1/tasks/clear` | Forget finished tasks (`{ "cleared": 3 }`) |

The request that started a task still answers when it is done. The report of a cancelled scan, import, organize run, or sync has `"stopped": true`.

### Issue Reporting

| Method & Path | Description |
| --- | --- |
| `GET /api/v1/github/status` | `{ "configured": bool, "repo": "owner/repo", "log_file_available": bool }` |
| `POST /api/v1/github/issues` | Create an issue in `github.repo`; returns `201` with `{ "number": 42, "html_url": "..." }` |

```json
{
  "title": "It broke",
  "description": "Optional Markdown",
  "kind": "bug",
  "context": { "platform": "web", "screen": "/inbox", "viewport": "1280x800", "client_info": "..." },
  "attach_logs": false
}
```

Only `title` (at most 256 characters), `context.platform`, and `context.screen` are required. `kind` is `none`, `bug`, or `enhancement`. Without a `github.token` the answer is `400`, and `502` if GitHub refuses the request, with its reason in the message.
