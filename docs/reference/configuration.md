# Configuration Reference

DSOT uses a **layered, device-local** `config.toml` that is never synced between devices.

## Precedence Order (Lowest → Highest)

1. Built-in defaults
2. OS config file (e.g. `~/.config/dsot/config.toml` on Linux, `~/Library/Application Support/dsot/config.toml` on macOS, `%APPDATA%\dsot\config.toml` on Windows)
3. `--config <PATH>` file (if passed)
4. `DSOT_*` environment variables
5. CLI flags (`--data-dir`, `--bind`, `--http`, etc.)

DSOT validates every field independently: a single invalid value logs a warning and falls back to its default without discarding the rest of your file. Run `dsot config check` to validate strictly.

When edited through the Web, Desktop, or Android Settings UI, DSOT uses a comment-preserving `toml_edit` writer so your hand-written `# comments` stay intact.

---

## General, Device & Logging

| Key | Type | Default | Env Variable | Description |
| --- | --- | --- | --- | --- |
| `data_dir` | Path | OS data dir | `DSOT_DATA_DIR` | Directory for `dsot.db`, `device.key`, `http_auth.json`, caches |
| `device.name` | String | Hostname | `DSOT_DEVICE_NAME` | Human-readable device name shown to peers |
| `log.level` | Enum | `"info"` | `DSOT_LOG_LEVEL` | `trace`, `debug`, `info`, `warn`, or `error` (`RUST_LOG` also works) |
| `log.file` | Path? | `None` | `DSOT_LOG_FILE` | Optional log file written alongside stderr (append mode) |

---

## Networking (`[network]`)

| Key | Type | Default | Env Variable | Description |
| --- | --- | --- | --- | --- |
| `network.enabled` | Bool | `true` | `DSOT_NETWORK_ENABLED` | Enable Iroh P2P networking |
| `network.lazy` | Bool | `false` | `DSOT_NETWORK_LAZY` | Start networking only when first needed |
| `network.headless` | Bool | `false` | `DSOT_NETWORK_HEADLESS` | Headless/always-on node mode |
| `network.relay_enabled` | Bool | `true` | `DSOT_NETWORK_RELAY_ENABLED` | Set `false` for strict LAN-only operation (no relays) |
| `network.relay_urls` | List\<URL\> | `[]` | `DSOT_NETWORK_RELAY_URLS` | Comma-separated self-hosted Iroh relay URLs (empty = public Iroh relays) |
| `network.peer_priority` | u16 | `50` | `DSOT_NETWORK_PEER_PRIORITY` | Read priority for paired devices (lower = tried first) |
| `network.auto_sync_on_start` | Bool | `true` | `DSOT_NETWORK_AUTO_SYNC_ON_START` | Sync when networking starts |
| `network.auto_sync_interval_secs` | u64 | `900` | `DSOT_NETWORK_AUTO_SYNC_INTERVAL_SECS` | Sync every so many seconds (`0` = never) |
| `network.auto_sync_debounce_secs` | u64 | `10` | `DSOT_NETWORK_AUTO_SYNC_DEBOUNCE_SECS` | Sync once nothing changed on this device for so many seconds (`0` = not after changes). Changes to queues only wait for half a second, unless this is `0` |

Automatic syncs only happen while DSOT stays open (Desktop, Android, `dsot serve`), not in other CLI commands. These three settings are used without a restart.

---

## Playback (`[playback]`)

Which [queues](../guide/playback.md#which-queues-are-kept) are deleted when this device starts a new one. Those that a device is using always stay.

| Key | Type | Default | Env Variable | Description |
| --- | --- | --- | --- | --- |
| `playback.queue_prune_min_duration_secs` | u64 | `1800` | `DSOT_PLAYBACK_QUEUE_PRUNE_MIN_DURATION_SECS` | Delete queues that are shorter than this *and* have at most `queue_prune_min_tracks` tracks (`0` = keep them) |
| `playback.queue_prune_min_tracks` | Number | `4` | `DSOT_PLAYBACK_QUEUE_PRUNE_MIN_TRACKS` | See above (`0` = keep short queues) |
| `playback.queue_max_saved` | Number | `50` | `DSOT_PLAYBACK_QUEUE_MAX_SAVED` | Delete the oldest queues if there are more (`0` = no limit) |

---

## Online Catalogs (`[catalog]` & `[musicbrainz]`)

| Key | Type | Default | Env Variable | Description |
| --- | --- | --- | --- | --- |
| `catalog.providers` | List | `["deezer", "musicbrainz", "discogs"]` | `DSOT_CATALOG_PROVIDERS` | Fallback order for album import and search |
| `catalog.deezer.enabled` | Bool | `true` | `DSOT_DEEZER_ENABLED` | Enable Deezer provider |
| `catalog.deezer.base_url` | URL? | `None` | `DSOT_DEEZER_BASE_URL` | Custom Deezer API base URL (testing/mirror) |
| `catalog.discogs.enabled` | Bool | `true` | `DSOT_DISCOGS_ENABLED` | Enable Discogs provider |
| `catalog.discogs.token` | Secret? | `None` | `DSOT_DISCOGS_TOKEN` | Discogs personal access token (skipped if unset) |
| `catalog.discogs.base_url` | URL? | `None` | `DSOT_DISCOGS_BASE_URL` | Custom Discogs API base URL |
| `musicbrainz.contact` | String? | `None` | `DSOT_MUSICBRAINZ_CONTACT` | Email or URL sent in MusicBrainz `User-Agent` |
| `musicbrainz.base_url` | URL? | `None` | `DSOT_MUSICBRAINZ_BASE_URL` | Custom MusicBrainz mirror URL |

---

## Storage (`[storage]`)

| Key | Type | Default | Env Variable | Description |
| --- | --- | --- | --- | --- |
| `storage.cache_max_bytes` | u64 | `10737418240` (10 GiB) | `DSOT_STORAGE_CACHE_MAX_BYTES` | Target size for `dsot file cache prune` |
| `storage.cache_priority` | u16 | `20` | `DSOT_STORAGE_CACHE_PRIORITY` | Read priority of the local download cache |
| `storage.mirror_max_concurrent` | usize | `1` | `DSOT_STORAGE_MIRROR_MAX_CONCURRENT` | Files [mirrored](../guide/storage.md#automatic-nas--archive-mirroring) at the same time (`1` to `8`) |
| `storage.mirror_max_bytes_per_sec` | u64 | `0` | `DSOT_STORAGE_MIRROR_MAX_BYTES_PER_SEC` | Speed limit for all mirrored files together (`0` for no limit) |

### Local Volumes (`[storage.local.<name>]`)

```toml
[storage.local.usb]
path = "/mnt/usb/Music"
priority = 10               # default: 10
mode = "read_only"          # "read_only" (default) or "managed"
layout = "{artist}/{album}/{disc}-{track:02} - {title}.{ext}"
advertise_to_peers = true   # default: true (set false for removable players)
no_metadata = false         # default: false (true protects files from write-tags)
auto_mirror = false         # default: false (true copies the whole library here; needs "managed")
```

### S3 Backends (`[storage.s3.<name>]`)

```toml
[storage.s3.cloud]
bucket = "my-music"
region = "us-east-1"
endpoint = "https://s3.example.com"  # optional for AWS S3
prefix = "audio/"                    # optional key prefix
priority = 100                       # default: 100
mode = "managed"                     # "read_only" or "managed"
path_style = false                   # true for MinIO / some S3 clones
no_metadata = true                   # default: true (protects S3 content hashes)
auto_mirror = false                  # default: false (true uploads the whole library; needs "managed")
access_key_id = ""                   # prefer DSOT_S3_<NAME>_ACCESS_KEY_ID
secret_access_key = ""               # prefer DSOT_S3_<NAME>_SECRET_ACCESS_KEY
```

---

## HTTP Server (`[http]`)

| Key | Type | Default | Env Variable | Description |
| --- | --- | --- | --- | --- |
| `http.enabled` | Bool | `false` | `DSOT_HTTP_ENABLED` | Start HTTP server during `dsot serve` |
| `http.bind` | SocketAddr | `"127.0.0.1:8080"` | `DSOT_HTTP_BIND` | Bind address (`0.0.0.0:8080` for LAN/Docker) |
| `http.auth_required` | Bool | `true` | `DSOT_HTTP_AUTH_REQUIRED` | Require login/Bearer token (can only be `false` on loopback unless `--allow-insecure-no-auth`) |
| `http.secure_cookies` | Bool | `false` | `DSOT_HTTP_SECURE_COOKIES` | Set `Secure` cookie flag (enable behind HTTPS reverse proxy) |
| `http.web_dir` | Path? | `<data_dir>/web` | `DSOT_HTTP_WEB_DIR` | Directory served as the static Web UI |
| `http.web_release_url` | URL? | GitHub Releases | `DSOT_HTTP_WEB_RELEASE_URL` | Override default URL used by `dsot web install` |

---

## Issue Reporting (`[github]`)

"Report an issue" in the Web, Desktop, and Android apps creates an issue in this GitHub repository.

| Key | Type | Default | Env Variable | Description |
| --- | --- | --- | --- | --- |
| `github.token` | Secret? | `None` | `DSOT_GITHUB_TOKEN` | Fine-grained personal access token for the repository with **Issues: Read and write** |
| `github.repo` | String | `"Davidblkx/dsot"` | `DSOT_GITHUB_REPO` | `owner/repo` or `https://github.com/owner/repo` |
| `github.default_labels` | List | `[]` | `DSOT_GITHUB_DEFAULT_LABELS` | Labels added to every issue, next to the one of its kind |
| `github.base_url` | URL? | `None` | `DSOT_GITHUB_BASE_URL` | Custom API base URL (GitHub Enterprise/testing) |

The token stays on this device: it is never synced, shown, or logged. Changes to this section are used without a restart.

Reports include the DSOT version, platform, screen, window size, and browser or phone model. The last 200 lines (at most 32 KiB) of `log.file` are only attached if you ask for it. Tokens and passwords are removed from them, but names of files, folders, and devices are not, so read them first if the repository is public.

Additional auth bootstrap variable (not stored in `config.toml`):
- `DSOT_HTTP_PASSWORD` — Sets the initial Web UI password on startup if no password exists yet in `<data_dir>/http_auth.json`.
