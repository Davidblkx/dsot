# CLI Command Reference

Run `dsot <command> --help` at any time for full argument details.

## Global Flags

These flags work with every command:

| Flag | Description |
| --- | --- |
| `--config <PATH>` | Layer an extra TOML config file on top of the OS config file |
| `--data-dir <PATH>` | Override the data directory (`dsot.db`, `device.key`, `http_auth.json`, caches) |
| `--json` | Emit machine-readable JSON output for scripts |

---

## Setup & Configuration

| Command | Description |
| --- | --- |
| `dsot info` | Print `dsot-cli` and `dsot-core` versions |
| `dsot init [--name <NAME>]` | Initialize data directory, device identity key, SQLite database, and optional config file |
| `dsot config init` | Write a commented default `config.toml` |
| `dsot config show` | Print the resolved effective configuration (secrets redacted as `***`), with `(synced)` or `(environment)` after settings that do not come from `config.toml`. With `--json`, these are in `synced_keys` and `env_overridden_keys` |
| `dsot config check` | Validate `config.toml` and the environment strictly, exiting non-zero on any warning or error |
| `dsot config set-shared <KEY> [VALUE]` | Change a [synced setting](./configuration.md#synced-settings) for all your devices. Reads the value from standard input if omitted; an empty one unsets it |
| `dsot config unset-shared <KEY>` | Stop syncing a setting: every device uses its own `config.toml` again |

---

## Library & Search

| Command | Subcommands / Usage |
| --- | --- |
| `dsot search <QUERY>...` | Full-text FTS5 search across artists, composers, release groups, releases, recordings, and playlists |
| `dsot artist` | `add`, `list`, `show`, `update`, `delete`, `alias-add` |
| `dsot artist duplicates` | List [artists that may be the same](../guide/artists-and-activity.md#merging-duplicate-artists) |
| `dsot artist merge <TARGET_ID> <SOURCE_ID>...` | Turn artists into one; the first one stays, and audio files are not modified |
| `dsot artist enrich <ID> [--provider <NAME>] [--from <PROVIDER:ID>] [--overwrite] [--dry-run]` | Complete an artist with data from online catalogs; only fills empty fields unless `--overwrite` is given |
| `dsot album list` | [Albums](../guide/albums-and-composers.md) with their artist, year, type, and number of editions |
| `dsot album set-year <ALBUM_ID> <YEAR>` | Set the original year; `--clear` instead of the year removes it |
| `dsot album set-default <ALBUM_ID> <RELEASE_ID>` | Choose the edition to open; `--clear` instead of the release removes the choice |
| `dsot album set-composers <ALBUM_ID> [COMPOSER_ID]...` | Replace the composers of an album; none removes them all |
| `dsot composer` | `list`, `add <NAME> [--sort-name] [--disambiguation] [--mbid]`, `show`, `delete` |
| `dsot release create-edition <RELEASE_ID> --from <PROVIDER:ID> [--set-default]` | Create a [virtual edition](../guide/albums-and-composers.md#the-original-track-list-from-a-deluxe-release) that plays the files of a release |
| `dsot release-group` | `add`, `list`, `show`, `delete` |
| `dsot release` | `add`, `list`, `show`, `delete` |
| `dsot recording` | `add`, `list`, `show`, `delete` |
| `dsot track` | `add`, `list`, `delete` |
| `dsot playlist` | `list`, `show`, `delete`; `duplicate <ID> [--name <NAME>]` |
| `dsot playlist create <NAME> [--description <TEXT>] [--recording <ID>]...` | Create a [playlist](../guide/playback.md#playlists) |
| `dsot playlist add <ID> [RECORDING_ID]... [--release <ID>]` | Append recordings, or everything on a release |
| `dsot queue` | `list`, `show [ID]` (without an id, the one that this device uses), `shuffle`, `delete` |
| `dsot queue resume <ID>` | Use a [queue](../guide/playback.md#queues) on this device, without playing it |
| `dsot queue sync-to-playlist <ID> <PLAYLIST_ID>` | Make a queue the same as a playlist, except for the current track |
| `dsot queue save-as-playlist <ID> <NAME>` | Create a playlist with what is in a queue |
| `dsot inbox` | `add`, `list`, `resolve`, `fail`, `reopen`, `delete` |

---

## Online Catalogs

| Command | Description |
| --- | --- |
| `dsot catalog providers` | Show configured catalog providers (`deezer`, `musicbrainz`, `discogs`), priority order, and readiness |
| `dsot catalog search <QUERY> [--artist <NAME>] [--provider <NAME>]` | Search releases across the provider chain or a single provider |
| `dsot catalog import <PROVIDER:ID>` | Import a release (e.g. `deezer:302127`, `discogs:249504`, `musicbrainz:<UUID>`) into the library |
| `dsot mb search` / `dsot mb import` | Direct MusicBrainz search and import shortcuts |

---

## Storage & Audio Files

| Command | Description |
| --- | --- |
| `dsot storage status` | List all storages (local, cache, peers, S3) in priority order with health status and files still to mirror |
| `dsot storage mirror [--volume <NAME>]` | Copy every file of the library to a `managed` storage, or to all with `auto_mirror`, once |
| `dsot storage remap <VOLUME> <NEW_PATH>` | Update a moved local volume's path in `config.toml` without re-indexing |
| `dsot file scan` | Index local volumes read-only (reads tags via `lofty`, hashes with BLAKE3) |
| `dsot file import <DIR> [--dry-run] [--move] [--provider <P>] [--release-id <P:ID>] [--mbid <UUID>] [--as-is]` | Match album folders against online catalogs and copy/move into a managed volume |
| `dsot file organize [--volume <NAME>] [--dry-run]` | Rename/move files in a managed volume to match its `layout` template |
| `dsot file write-tags [--volume <NAME>] [--dry-run]` | Write catalog metadata into local audio files (skips `no_metadata` assets) |
| `dsot file list` | List indexed audio assets |
| `dsot file show <ASSET_ID>` | Show an asset's metadata and all known copies/locations |
| `dsot play <ID> [--volume <0-100>]` | Play a recording (its best file) or an audio file until it ends or you press Ctrl-C. Downloads it first if needed. Not in the Docker image. See [Playing Music](../guide/playback.md) |
| `dsot play --release <ID>` / `--playlist <ID>` / `--queue <ID>` | Start a [queue](../guide/playback.md#queues) with a release or playlist, or go on with a queue, and play it until its end or Ctrl-C |
| `dsot file fetch <ASSET_ID>` | Download an asset from the highest-priority available peer or S3 bucket |
| `dsot file pin <ASSET_ID>` / `unpin <ASSET_ID>` | Keep an asset in local cache across prunes / allow eviction again |
| `dsot file dangling [--volume <NAME>] [--delete]` | List audio files in `managed` local volumes that are not in the library, or delete them |
| `dsot file cache status` / `prune` | Inspect or shrink the local download cache to `storage.cache_max_bytes` |
| `dsot file upload <ASSET_ID> <STORAGE>` | Copy a single asset to a managed local volume or S3 bucket |
| `dsot file sync-to <STORAGE> [--pinned \| --artist <ID> \| --release <ID>]` | Bulk-copy matching assets to a managed volume or S3 bucket |
| `dsot file remove-copy <ASSET_ID> <STORAGE>` | Delete an asset's copy from a managed storage |

---

## Devices, Sync & Server

| Command | Description |
| --- | --- |
| `dsot device info` | Show this device's name and Iroh `EndpointId` |
| `dsot device list` | List paired devices |
| `dsot device invite` | Print a one-time `dsot1...` pairing ticket and wait for the peer |
| `dsot device pair <TICKET> [--replace]` | Join the library of another device using a pairing ticket; `--replace` allows replacing a library on this device (audio files are kept) |
| `dsot device remove <TARGET>` | Revoke a paired device's access |
| `dsot sync [TARGET] [--addr <IP:PORT>]` | Sync with one paired device or the whole network |
| `dsot serve [--invite] [--http] [--bind <ADDR>] [--allow-insecure-no-auth]` | Stay online for P2P sync and optionally serve the HTTP API + Web UI (`--bind` implies `--http`) |
| `dsot http set-password` | Set or replace the Web UI password (invalidates existing sessions) |
| `dsot http token create <NAME>` / `list` / `revoke <ID_OR_NAME>` | Manage Bearer API tokens (`dsot_tok_...`) |
| `dsot web install [--file <ZIP> \| --url <URL>] [--version <VER>] [--sha256 <HEX>] [--no-verify]` | Download, verify, and atomically install the static Web UI bundle |
| `dsot web status` | Show whether the Web UI bundle is installed and where |
