# Data Model & SQLite Schema

All persistent application state lives in a single SQLite database (`<data_dir>/dsot.db`), currently at **schema migration version 8** (`crates/core/src/storage/sql/001_sync.sql` through `008_library_settings.sql`).

Every table uses SQLite `STRICT` mode.

---

## Storage Layers in `dsot.db`

Tables in `dsot.db` fall into four categories:

| Category | Tables | Synced? | Notes |
| --- | --- | :---: | --- |
| **Sync engine** | `sync_cells`, `sync_merkle` | Source of truth | Cell-level LWW-CRDT store + Merkle tree hashes for peer diffing. |
| **Synced domain projections** | `artists`, `artist_aliases`, `composers`, `release_groups`, `release_group_composers`, `release_group_contributors`, `releases`, `recordings`, `tracks`, `external_ids`, `audio_assets`, `file_locations`, `playlists`, `playlist_items`, `queues`, `queue_items`, `inbox_items`, `paired_devices`, `library_settings` | Yes | Materialized views projected from `sync_cells`. Always rebuildable. Soft-deleted via `deleted = 1`. |
| **FTS5 search indexes** | `artists_fts`, `composers_fts`, `release_groups_fts`, `releases_fts`, `recordings_fts`, `tracks_fts`, `playlists_fts`, `inbox_items_fts` | Rebuilt locally | Maintained automatically by SQLite triggers; excludes `deleted = 1` rows. |
| **Device-local tables** | `meta`, `local_files`, `file_pins`, `local_volumes` | **No** | Strictly local to this device; never written to `sync_cells`. |

---

## Entity-Relationship Diagram (Synced Domain)

```mermaid
erDiagram
    artists ||--o{ artist_aliases : "has aliases"
    artists ||--o{ release_groups : "primary artist"
    artists ||--o{ release_group_contributors : "contributes to"
    artists ||--o{ recordings : "track artist (optional)"

    composers ||--o{ release_group_composers : "composed"
    release_groups ||--o{ release_group_composers : "has composers"
    release_groups ||--o{ release_group_contributors : "has contributors"

    release_groups ||--o{ releases : "has editions"
    release_groups ||--o| releases : "default_release_id"
    releases ||--o| releases : "derived_from_release_id (virtual edition)"

    releases ||--o{ tracks : "contains"
    recordings ||--o{ tracks : "appears as"

    recordings ||--o{ audio_assets : "encoded as"
    audio_assets ||--o{ file_locations : "stored at"

    playlists ||--o{ playlist_items : "contains"
    recordings ||--o{ playlist_items : "referenced by"

    queues ||--o{ queue_items : "contains"
    queues ||--o| queue_items : "active_item_id"
    queues ||--o| playlists : "source_playlist_id"
    recordings ||--o{ queue_items : "referenced by"
```

> **Soft references:** None of these relationships use SQL `FOREIGN KEY` constraints. Because CRDT sync batches can arrive in any order—and because deleting a parent entity leaves referencing rows intact—UIs must handle missing/deleted related entities gracefully (for example, `ReleaseGroupDetails.artist` is `Option<Artist>`).

---

## Common Conventions Across Synced Tables

- **`seq INTEGER PRIMARY KEY`:** Local SQLite rowid so FTS5 indexes stay stable across `VACUUM`. Never synced.
- **`id BLOB NOT NULL UNIQUE`:** 16-byte raw `EntityId` (UUIDv7, time-ordered). Serialized as a canonical UUID string in JSON/CLI/FFI.
- **`deleted INTEGER NOT NULL DEFAULT 0`:** Tombstone flag (`0` = active, `1` = deleted). **Deletion is permanent**—saving a deleted entity again fails with `NotFound`. Reads filter out `deleted = 1` automatically.
- **Partial updates:** Writing an entity diffs each column against `sync_cells` and only emits HLC-stamped cells for columns that actually changed, preserving concurrent edits to other columns on other devices.
- **Lossless enums:** Text enum columns accept unknown future strings (`Custom(String)`) without failing deserialization, enabling forward-compatible schema evolution.

---

## Synced Domain Tables

### 1. Catalog & Album Model

In user-facing terminology, a **`release_group` is an Album** and each **`release` is an Edition** of that album.

#### `artists` (FTS5: `name`, `sort_name`)
| Column | Type | Notes |
| --- | --- | --- |
| `id` | `BLOB` (UUIDv7) | Primary entity ID |
| `mbid` | `TEXT?` | Optional MusicBrainz ID (indexed) |
| `name` | `TEXT` | Display name (required) |
| `sort_name` | `TEXT?` | Sort key (e.g., `"Beatles, The"`) |
| `disambiguation` | `TEXT?` | Disambiguating note |
| `deleted` | `INTEGER` | Soft-delete tombstone |

#### `artist_aliases`
| Column | Type | Notes |
| --- | --- | --- |
| `id` | `BLOB` (UUIDv7) | Primary entity ID |
| `artist_id` | `BLOB` | Soft ref → `artists.id` (indexed) |
| `name` | `TEXT` | Alternate name / spelling (also created automatically on artist merge or name overwrite during enrich) |
| `deleted` | `INTEGER` | Soft-delete tombstone |

#### `composers` (FTS5: `name`, `sort_name`)
| Column | Type | Notes |
| --- | --- | --- |
| `id` | `BLOB` (UUIDv7) | Primary entity ID |
| `mbid` | `TEXT?` | Optional MusicBrainz ID (indexed) |
| `name` | `TEXT` | Display name (required) |
| `sort_name` | `TEXT?` | Sort key (e.g., `"Chopin, Frédéric"`) |
| `disambiguation` | `TEXT?` | Disambiguating note |
| `deleted` | `INTEGER` | Soft-delete tombstone |

#### `release_groups` — Albums (FTS5: `title`)
| Column | Type | Notes |
| --- | --- | --- |
| `id` | `BLOB` (UUIDv7) | Primary entity ID |
| `mbid` | `TEXT?` | Optional MusicBrainz ID (indexed) |
| `artist_id` | `BLOB` | Soft ref → `artists.id` (indexed) |
| `title` | `TEXT` | Album title |
| `primary_type` | `TEXT?` | `ReleaseGroupType` enum (`album`, `single`, `ep`, `broadcast`, `live`, `compilation`, `soundtrack`, `other`, `unknown`) |
| `first_release_year` | `INTEGER?` | Original release year across all editions. When `NULL`, `effective_year` falls back to the earliest release date among its editions. |
| `default_release_id` | `BLOB?` | Soft ref → `releases.id`. Preferred edition to open for this album. `effective_release_id` uses this if set, else the sole release if there is only one. |
| `deleted` | `INTEGER` | Soft-delete tombstone |

#### `release_group_composers` & `release_group_contributors`
Many-to-many join tables linking an album (`release_group_id`) to `composer_id` or contributing `artist_id`. Each link row has its own `id` (UUIDv7) and `deleted` tombstone. Contributing artists cause the album to appear under **Appears On** on that artist's discography (alongside albums where the artist appears on individual tracks).

#### `releases` — Editions (FTS5: `title`, `barcode`, `label`)
| Column | Type | Notes |
| --- | --- | --- |
| `id` | `BLOB` (UUIDv7) | Primary entity ID |
| `mbid` | `TEXT?` | Optional MusicBrainz ID (indexed) |
| `release_group_id` | `BLOB` | Soft ref → `release_groups.id` (indexed) |
| `title` | `TEXT` | Edition title |
| `barcode` | `TEXT?` | UPC/EAN barcode |
| `release_date` | `TEXT?` | ISO-style date string (`YYYY`, `YYYY-MM`, or `YYYY-MM-DD`) |
| `country` | `TEXT?` | Release country code (e.g. `US`, `GB`, `JP`) |
| `format` | `TEXT?` | Media format (e.g. `CD`, `Digital Media`, `12" Vinyl`) |
| `label` | `TEXT?` | Record label |
| `derived_from_release_id` | `BLOB?` | Soft ref → `releases.id`. Non-null for **virtual editions**, whose tracks reuse the `recording_id`s (and therefore audio files) of another owned release without copying files. |
| `deleted` | `INTEGER` | Soft-delete tombstone |

#### `recordings` (FTS5: `title`, `isrc`)
| Column | Type | Notes |
| --- | --- | --- |
| `id` | `BLOB` (UUIDv7) | Primary entity ID |
| `mbid` | `TEXT?` | Optional MusicBrainz ID (indexed) |
| `artist_id` | `BLOB?` | Soft ref → `artists.id` (indexed). Allows track-level featured/compilation artists distinct from the album artist. |
| `title` | `TEXT` | Recording title |
| `duration_ms` | `INTEGER?` | Duration in milliseconds |
| `isrc` | `TEXT?` | International Standard Recording Code |
| `deleted` | `INTEGER` | Soft-delete tombstone |

#### `tracks` (FTS5: `title`)
| Column | Type | Notes |
| --- | --- | --- |
| `id` | `BLOB` (UUIDv7) | Primary entity ID |
| `mbid` | `TEXT?` | Optional MusicBrainz ID (indexed) |
| `release_id` | `BLOB` | Soft ref → `releases.id` (indexed) |
| `recording_id` | `BLOB` | Soft ref → `recordings.id` (indexed). Multiple tracks across editions (including virtual editions) can point to the same recording. |
| `disc_number` | `INTEGER` | 1-based disc number |
| `position` | `INTEGER` | 1-based track number on the disc |
| `title` | `TEXT` | Track title on this specific release |
| `deleted` | `INTEGER` | Soft-delete tombstone |

#### `external_ids`
| Column | Type | Notes |
| --- | --- | --- |
| `id` | `BLOB` (UUIDv7) | Primary entity ID |
| `entity_kind` | `TEXT` | `EntityKind` enum (`artist`, `release_group`, `release`, `recording`, `track`, `composer`, etc.) |
| `entity_id` | `BLOB` | Soft ref to the entity's `id` |
| `provider` | `TEXT` | Lowercase provider name (`deezer`, `discogs`, `musicbrainz`, …) |
| `external_id` | `TEXT` | Provider-specific identifier |
| `deleted` | `INTEGER` | Soft-delete tombstone |

---

### 2. Digital Audio Assets & Locations

#### `audio_assets`
Represents a specific encoded audio file identified by its BLAKE3 content hash.

| Column | Type | Notes |
| --- | --- | --- |
| `id` | `BLOB` (UUIDv7) | Primary entity ID |
| `blake3` | `TEXT` | Hex-encoded BLAKE3 content hash (indexed) |
| `recording_id` | `BLOB?` | Soft ref → `recordings.id` (indexed). A recording may have multiple assets (e.g., FLAC + Opus). |
| `codec` | `TEXT` | `AudioCodec` enum (`flac`, `mp3`, `opus`, `aac`, `ogg_vorbis`, `wav`, `alac`, or custom such as `aac_adts`) |
| `bitrate_kbps` | `INTEGER?` | Average bitrate in kbps |
| `sample_rate_hz` | `INTEGER?` | Sample rate in Hz |
| `channels` | `INTEGER?` | Channel count |
| `duration_ms` | `INTEGER?` | Probed duration in ms |
| `byte_size` | `INTEGER` | File size in bytes |
| `deleted` | `INTEGER` | Soft-delete tombstone |

#### `file_locations`
Records every *shareable* location where an `audio_asset` can be fetched by peers. Never contains local filesystem paths or credentials.

| Column | Type | Notes |
| --- | --- | --- |
| `id` | `BLOB` (UUIDv7) | Primary entity ID |
| `asset_id` | `BLOB` | Soft ref → `audio_assets.id` (indexed) |
| `backend_kind` | `TEXT` | `BackendKind` enum (`peer`, `s3`, `google_drive`) |
| `backend_ref` | `TEXT` | Peer's Iroh `EndpointId` (for `peer`) or configured backend name (for `s3`) |
| `locator` | `TEXT` | BLAKE3 hash (for `peer`) or S3 object key (for `s3`) |
| `deleted` | `INTEGER` | Soft-delete tombstone |

---

### 3. Playlists & Persistent Queues

Both `playlist_items` and `queue_items` use **floating-point fractional `position` (`REAL`)** so reordering a single item updates only that item's `position` cell instead of rewriting the whole list. Duplicate `recording_id`s are allowed in both playlists and queues.

#### `playlists` (FTS5: `name`, `description`)
| Column | Type | Notes |
| --- | --- | --- |
| `id` | `BLOB` (UUIDv7) | Primary entity ID |
| `name` | `TEXT` | Playlist name |
| `description` | `TEXT?` | Optional description |
| `created_at_ms` | `INTEGER` | Creation timestamp (Unix ms) |
| `updated_at_ms` | `INTEGER` | Last modified timestamp (Unix ms) |
| `deleted` | `INTEGER` | Soft-delete tombstone |

#### `playlist_items`
| Column | Type | Notes |
| --- | --- | --- |
| `id` | `BLOB` (UUIDv7) | Primary item ID |
| `playlist_id` | `BLOB` | Soft ref → `playlists.id` (indexed with `position`) |
| `recording_id` | `BLOB` | Soft ref → `recordings.id` |
| `position` | `REAL` | Fractional sort order |
| `added_at_ms` | `INTEGER` | Timestamp added (Unix ms) |
| `deleted` | `INTEGER` | Soft-delete tombstone |

#### `queues`
| Column | Type | Notes |
| --- | --- | --- |
| `id` | `BLOB` (UUIDv7) | Primary entity ID |
| `name` | `TEXT?` | Optional display name (defaults to source album/playlist title when started) |
| `device_id` | `TEXT` | Iroh `EndpointId` of the device that created the queue |
| `device_name` | `TEXT` | Device name at creation time |
| `created_at_ms` | `INTEGER` | Creation timestamp (Unix ms) |
| `updated_at_ms` | `INTEGER` | Last modified timestamp (Unix ms, indexed) |
| `live` | `INTEGER` | `1` while active on its originating device, `0` otherwise |
| `active_item_id` | `BLOB?` | Soft ref → `queue_items.id` (current track cursor) |
| `loop_mode` | `TEXT` | `LoopMode` enum (`off`, `queue`, `track`) |
| `source_playlist_id` | `BLOB?` | Soft ref → `playlists.id` if started from or synced to a playlist |
| `deleted` | `INTEGER` | Soft-delete tombstone |

#### `queue_items`
| Column | Type | Notes |
| --- | --- | --- |
| `id` | `BLOB` (UUIDv7) | Primary item ID |
| `queue_id` | `BLOB` | Soft ref → `queues.id` (indexed with `position`) |
| `recording_id` | `BLOB` | Soft ref → `recordings.id` |
| `position` | `REAL` | Fractional sort order |
| `added_at_ms` | `INTEGER` | Timestamp added (Unix ms) |
| `deleted` | `INTEGER` | Soft-delete tombstone |

---

### 4. Inbox, Devices & Synced Settings

#### `inbox_items` (FTS5: `content`)
| Column | Type | Notes |
| --- | --- | --- |
| `id` | `BLOB` (UUIDv7) | Primary entity ID |
| `kind` | `TEXT` | `InboxKind` enum (`artist`, `release`, `track`, `link`, `file`, `note`) |
| `content` | `TEXT` | Free-form text, or structured JSON for unmatched import folders (containing folder path + up to 6 suggested catalog hits) |
| `status` | `TEXT?` | `InboxStatus` enum (`pending`, `resolved`, `failed`) |
| `resolved_id` | `BLOB?` | Soft ref to the entity created/linked when resolved |
| `deleted` | `INTEGER` | Soft-delete tombstone |

#### `paired_devices`
| Column | Type | Notes |
| --- | --- | --- |
| `id` | `BLOB` (UUIDv7) | Primary entity ID |
| `endpoint_id` | `TEXT` | Iroh `EndpointId` (indexed) |
| `name` | `TEXT` | Human-readable device name |
| `last_seen_ms` | `INTEGER?` | Last successful sync timestamp (Unix ms) |
| `deleted` | `INTEGER` | Soft-delete tombstone |

#### `library_settings`
Stores settings shared across all paired devices (catalogs, playback queue pruning, GitHub issue reporting). Its `id` is deterministically derived from `setting_key` so every device writes to the same row and converges via LWW.

| Column | Type | Notes |
| --- | --- | --- |
| `id` | `BLOB` | Deterministic ID derived from `setting_key` |
| `setting_key` | `TEXT` | Dotted config key (e.g., `catalog.providers`, `playback.queue_max_saved`, `github.repo`) (indexed) |
| `value_json` | `TEXT?` | JSON-encoded value (`NULL` means explicitly cleared across all devices) |
| `deleted` | `INTEGER` | `1` when unset via `unset-shared` (falls back to each device's `config.toml`) |

---

## Sync Infrastructure & Device-Local Tables

### Sync Engine (`sync_cells`, `sync_merkle`)
- `sync_cells(table_name, row_id, col_name, value, hlc)` — Primary CRDT journal; `hlc` is indexed for incremental scans.
- `sync_merkle(prefix, hash)` — Prefix-tree hashes used during Iroh sync sessions to locate differing subtrees without exchanging the full dataset.

### Device-Local Metadata (`meta`)
Key-value table (`key TEXT PRIMARY KEY, value TEXT NOT NULL`) storing strictly device-local state:
- `schema_migration_version` — Current SQL migration number (`8`).
- `schema_epoch` — Sync schema epoch for compatibility checks.
- `library_id` — UUID identifying which library network this device belongs to.
- `last_hlc` — Last persisted Hybrid Logical Clock value on this device.
- `active_queue_id` — `EntityId` of the queue currently selected on **this** device (each device tracks its own active queue independently).

### Device-Local File Tracking (`local_files`, `file_pins`, `local_volumes`)
- **`local_files(volume_name, rel_path, blake3, source, mtime_ms, byte_size, last_accessed_ms)`:** Maps local files on named volumes (`source = 'volume'`) and the download cache (`volume_name = '_cache'`, `source = 'cache'`) to their BLAKE3 hash, with mtime for incremental scanning and `last_accessed_ms` for LRU cache pruning.
- **`file_pins(asset_id, pinned_at_ms)`:** Assets pinned on this device so `cache prune` never evicts them.
- **`local_volumes(volume_name, volume_id)`:** Expected `.dsot-volume` marker UUID for each configured local volume, used to detect swapped/remounted drives and validate `storage remap`.
