# ADR 004: Digital Audio Files, Storage Volumes, Health/Priority Resolution, and Pluggable Backends

- **Status:** Accepted
- **Date:** 2026-12-29

## Context

DSOT's North Star splits lightweight metadata (replicated to every paired device) from large digital audio binaries (distributed selectively across internal disks, external hard drives, MP3 players/DAPs, home servers/NAS, peer devices, and cloud object storage).

In Milestone 1, we established the catalog model (`Artist → ReleaseGroup → Release → Recording → Track`), single-SQLite Cell-Level LWW sync (`schema_epoch = 1`), and Iroh peer pairing. Milestone 2 introduces digital audio files, named storage volumes, offline-first audio scanning, unified storage health & priority resolution, peer-to-peer content-addressed transfer (`iroh-blobs`), S3-compatible cloud backends, offline pin management, and organized file syncing (`sync-to`).

Key constraints:
1. **Zero-setup default + full collector flexibility:** Every DSOT instance should have a sane default local music folder out of the box, while also supporting additional read-only curated folders, external HDDs, MP3 players/DAPs, and cloud buckets.
2. **Any storage can be temporarily unavailable:** External drives and NFS mounts disconnect, peers go offline, and cloud buckets may be unreachable or unconfigured on a given device. Availability must be handled uniformly without fragile `removable` special cases or accidental index pruning.
3. **Never leak local paths or cloud credentials through P2P sync** (per [ADR 002](./002-configuration.md)): Absolute paths, volume mountpoints, and S3 secret keys belong strictly to each device's local database and `config.toml`.
4. **Clear read/write ownership:** Remote peers are always pull-only; local volumes and cloud backends explicitly opt into `read_only` vs. `managed` write capability.
5. **Additive schema evolution:** All Milestone 2 tables must stay within `schema_epoch = 1` so Milestone 1 and Milestone 2 devices continue to sync cleanly (per [ADR 001](./001-sync-and-schema-evolution.md)).

## Decision

### 1. Three-Layer Synced Model + Device-Local Index

We separate musical identity, encoded audio content, shareable remote locations, and device-local filesystem paths into four clean layers:

1. **`Recording` (synced — M1):** The musical work/recording.
2. **`AudioAsset` (synced — `audio_assets`):** A specific encoded audio binary identified by `EntityId` and its **32-byte BLAKE3 content hash** (64 lowercase hex chars), which is also its content-addressed `iroh-blobs` hash:
   - `id: EntityId`, `blake3: String`, `recording_id: Option<EntityId>`, `codec: AudioCodec` (lossless enum: `Flac`, `Mp3`, `Opus`, `Aac`, `OggVorbis`, `Wav`, `Alac`, `Custom(String)`), `bitrate_kbps: Option<u32>`, `sample_rate_hz: Option<u32>`, `channels: Option<u16>`, `duration_ms: Option<u64>`, `byte_size: u64`, `deleted: bool`.
3. **`FileLocation` (synced — `file_locations`):** Advertises *shareable* locations where an `AudioAsset` can be fetched without exposing local paths or credentials:
   - `id: EntityId`, `asset_id: EntityId`, `backend_kind: BackendKind` (`Peer`, `S3`, `GoogleDrive`, `Custom(String)`), `backend_ref: String` (for `Peer`: the device's `EndpointId`; for `S3`/`GoogleDrive`: the logical backend name, e.g. `"b2-archive"`), `locator: String` (for `Peer`: `blake3`; for `S3`: object key; for `GoogleDrive`: file ID), `deleted: bool`.
4. **`local_files` & `file_pins` (device-local SQLite tables — NOT in `sync_cells`):**
   - `local_files(volume_name, rel_path, blake3, source, mtime_ms, byte_size, last_accessed_ms)`: tracks every file present on *this* device by `(volume_name, rel_path)` rather than raw absolute paths—so if a drive mounts at a new path in `config.toml`, its indexed relative paths stay valid. `source` is `'volume'` (a named `[storage.local.<name>]` volume) or `'cache'` (`<data_dir>/blobs/`).
   - `file_pins(asset_id, pinned_at_ms)`: tracks assets pinned offline on *this* device so cache eviction never deletes them.

All new tables are added in migration `003_files.sql` under `schema_epoch = 1`.

### 2. Named Local Volumes, Sane Default Folder, and Managed Blob Cache

- **Sane default local music folder (`default` volume):** Every DSOT instance has a default local volume `"default"` pointing to `<os_audio_dir>/dsot` (resolved via `sysdirs::audio_dir()`, falling back to `<data_dir>/music` on headless servers), with `priority = 10`, `mode = "managed"`, and `advertise_to_peers = true`. Users can override it or add any number of extra named volumes under `[storage.local.<name>]` in `config.toml`:
  - `path: PathBuf`
  - `priority: u16` (lower = tried first; default `10`)
  - `mode: StorageMode` (`read_only` | `managed`; default `read_only` for user-added volumes so curated music folders are never accidentally modified)
  - `layout: Option<String>` (folder/filename template for `managed` writes, default `"{artist}/{album}/{disc}-{track:02} - {title}.{ext}"`)
  - `advertise_to_peers: bool` (default `true`; set `false` for transient devices like an MP3 player so they never clutter synced `file_locations`)
- **Managed blob cache (`<data_dir>/blobs/<aa>/<blake3>`):** Content-addressed offline cache (`storage.cache_priority`, default `20`; `storage.cache_max_bytes`, default 10 GiB) for files fetched from peers or cloud backends, with LRU eviction of **unpinned** cache entries only.

### 3. Unified Storage Health & Priority Resolution

Every storage backend implements a uniform health check rather than special-case `removable` flags:

```rust
pub enum StorageHealth {
    Available,
    Unavailable { reason: String },
}
```

- **Local volume health, remapping & safe pruning:**
  - Checks that `path` exists and is readable.
  - For `mode = "managed"` volumes, DSOT writes a `.dsot-volume` marker file containing a stable `volume_id` (UUID) at the volume root and verifies it on health checks.
  - Because `local_files` keys entries by `(volume_name, rel_path)` rather than absolute paths, remounting a drive at a new path or drive letter (`D:/` → `Z:/`) requires zero re-hashing or DB migration: `dsot storage remap <volume> <new_path>` verifies `<new_path>` exists (and matches `.dsot-volume` `volume_id` when present so the wrong drive cannot be bound by mistake) and updates only `storage.local.<volume>.path` in `config.toml` via `toml_edit`, preserving user comments and formatting.
  - For `mode = "read_only"` volumes that previously had indexed files but now appear completely empty (e.g. an unmounted mountpoint), `scan` treats the volume as `Unavailable` and refuses to prune unless `--force-prune` is passed.
- **Unified read priority across all storage types (lower = tried first):**
  1. Local volumes (`[storage.local.<name>]`, default `10`)
  2. Managed blob cache (`storage.cache_priority`, default `20`)
  3. Online paired `Peer`s via `iroh-blobs` (`network.peer_priority`, default `50`)
  4. Cloud backends (`[storage.s3.<name>]`, default `100`; configurable per backend so e.g. a LAN MinIO can be `35` while archival B2 is `100`)
- When resolving an `AudioAsset`, DSOT checks candidate sources in ascending `priority` order and skips any backend whose `health()` is `Unavailable`.

### 4. Unified Read/Write Capabilities (`read_only` vs. `managed`)

- **Remote DSOT Peers (`Peer`):** Always **read-only (pull-only)** over `iroh-blobs`. Each device decides what to fetch or pin locally; peers never push files onto another device's disk.
- **Local Volumes & Cloud Backends (`S3`, future `GoogleDrive`):** Share the exact same `StorageMode` (`read_only` | `managed`):
  - `read_only`: Scanning and reading only; `upload`, `remove-copy`, and `sync-to` refuse cleanly.
  - `managed`: Supports single-asset `upload` / `remove-copy` and bulk `sync-to <storage>` (using `layout` for local volumes like external HDDs or MP3 players, and `<prefix><blake3[0..2]>/<blake3>` keys for S3 buckets).

### 5. Offline-First Audio Scanning (`lofty`) & `iroh-blobs` P2P Transfer

- **Scanning:** `dsot file scan` uses `lofty` + streaming `blake3` completely offline, skipping unchanged files via `(volume_name, rel_path, mtime_ms, byte_size)`. Links recordings in priority order: embedded MBID → ISRC → embedded tags (creating local entities without requiring MBIDs) → untagged files queued into `InboxItem(kind = File)`.
- **P2P Transfer:** `iroh-blobs` runs on `DsotNode`'s existing `Endpoint` / `Router`, authenticated against `paired_devices` (non-deleted), serving `local_files` directly from disk without duplicating local music folders into `<data_dir>/blobs/`.
- **Cloud Storage:** S3-compatible `FileBackend` (AWS S3, Backblaze B2, Cloudflare R2, MinIO) in Milestone 2; Google Drive OAuth2 deferred cleanly to a follow-up using the exact same `FileBackend` trait and `BackendKind::GoogleDrive` location variant.

## Consequences

### Positive
- Works out of the box with a default local music folder while scaling seamlessly to multi-drive NAS setups, external HDDs, MP3 players, peers, and S3.
- Unified `health()` + `priority` eliminates `removable` special cases and prevents accidental index wipes when a drive or mount is offline.
- Unified `read_only` / `managed` capability model means `sync-to`, `upload`, and `remove-copy` work identically for an MP3 player, an external HDD, and an S3 bucket.
- Local paths and cloud secrets never enter `sync_cells`.
- Additive `schema_epoch = 1` migration proves mixed-version M1 ↔ M2 sync in practice.

### Negative / Trade-offs
- Scanning offline without MusicBrainz can create local `Artist`/`Release` rows without MBIDs that may later need enrichment/merging.
- Serving volume files directly over `iroh-blobs` requires verifying file availability on request and returning `BlobNotAvailable` cleanly if a volume was disconnected between scans.
