# Plan 002: Milestone 2 — Digital Files, Storage Volumes, P2P Transfer, and Cloud Backends

- **Status:** Approved
- **References:**
  - [README.md](../../README.md) (North Star & Milestone 2)
  - [ADR 001: Single-SQLite Storage, Cell-Level LWW Sync, and Schema Evolution](../../docs/adr/001-sync-and-schema-evolution.md)
  - [ADR 002: Layered, Resilient Device Configuration](../../docs/adr/002-configuration.md)
  - [ADR 003: Library-First Hybrid Runtime, Node Modes, and Iroh Relays](../../docs/adr/003-runtime-and-node-topology.md)
  - [ADR 004: Digital Audio Files, Storage Volumes, Health/Priority Resolution, and Pluggable Backends](../../docs/adr/004-digital-files-and-storage-backends.md)

## Goal

Deliver Milestone 2 end-to-end: **give every DSOT instance a sane default local music folder plus named local/external volumes and S3 backends with unified `health()` + `priority` resolution, index audio files offline with `lofty` + BLAKE3, sync 3-layer file metadata (`Recording` → `AudioAsset` → `FileLocation`), transfer verified audio over `iroh-blobs`, manage offline pins/cache eviction, and sync/organize files onto any `managed` local volume (external HDD, MP3 player) or S3 bucket.**

### Definition of Done

1. Every device has a default local music volume (`default`, `<os_audio_dir>/dsot` or `<data_dir>/music`) and can configure additional `[storage.local.<name>]` volumes (with `priority`, `mode = read_only | managed`, `layout`, `advertise_to_peers`) and `[storage.s3.<name>]` backends.
2. `dsot file scan` indexes all healthy local volumes offline using `lofty` + streaming BLAKE3, skips unmounted/unavailable volumes without pruning them, links/creates catalog entities (queuing untagged files in `InboxItem`), and advertises `Peer` locations only for volumes with `advertise_to_peers = true`.
3. Two paired `dsot-cli` nodes sync `AudioAsset` and `FileLocation` metadata over `/dsot/sync/1`; the device without a local copy fetches/pins it over `iroh-blobs` following unified `priority` order (`local volumes → cache → peers → S3`, skipping `Unavailable` backends).
4. `dsot file sync-to <storage>` and `dsot file upload` / `remove-copy` work identically for `managed` local volumes (e.g. external HDD or MP3 player using a clean folder `layout`) and `managed` S3-compatible buckets—and cleanly refuse `read_only` storages or `Peer`s.
5. Managed cache eviction (`dsot file cache prune`) respects `storage.cache_max_bytes`, never touches named volume files, and never evicts pinned assets.
6. All M2 tables land in additive migration `003_files.sql` under `schema_epoch = 1`, verified with a mixed-version M1 ↔ M2 sync test.

### Explicit Non-Goals (Deferred to Later Milestones)

- Audio playback, queue management, or playlists (Milestone 3)
- On-the-fly transcoding / format conversion (Milestone 3)
- Google Drive OAuth2 backend (follow-up task after M2 using the same `FileBackend` trait)
- Live filesystem watcher daemon / inotify auto-rescanning (manual `dsot file scan` in M2)
- Physical media copy tracking and concerts/events (Milestone 4)

---

## Phase 0: Milestone 1 Dogfood Polish

Small UX improvements surfaced during live two-machine testing:
- Read OS hostname natively (e.g., `/etc/hostname` on Linux / `COMPUTERNAME` on Windows) as fallback when `$HOSTNAME` is unset so devices default to their real hostname instead of `"dsot-device"`.
- Filter noisy stray-packet `iroh::protocol=error` by default in `dsot-cli` logger initialization (still overridable via `RUST_LOG` or `log.level = "debug"`).

---

## Phase 1: Storage Configuration (`crates/core/src/config/`)

Extend `DsotConfig` with `[storage]` following [ADR 002](../../docs/adr/002-configuration.md) (per-field fault isolation, unknown-key warnings, strict `dsot config check`, secret redaction in `dsot config show`):
- `storage.cache_max_bytes: u64` — managed blob cache soft cap under `<data_dir>/blobs/` (default 10 GiB).
- `storage.cache_priority: u16` — read priority for managed blob cache (default `20`).
- `network.peer_priority: u16` — read priority for paired peers over `iroh-blobs` (default `50`).
- `storage.local: BTreeMap<String, LocalVolumeConfig>` — always seeded with a sane `"default"` volume (`<sysdirs::audio_dir()>/dsot`, fallback `<data_dir>/music`; `priority = 10`, `mode = Managed`, `advertise_to_peers = true`) unless overridden in `config.toml`. Each entry supports:
  - `path: PathBuf`
  - `priority: u16` (default `10`)
  - `mode: StorageMode` (`ReadOnly` | `Managed`; default `ReadOnly` for user-added volumes, `Managed` for `"default"`)
  - `layout: String` (default `"{artist}/{album}/{disc}-{track:02} - {title}.{ext}"`)
  - `advertise_to_peers: bool` (default `true`)
- `storage.s3: BTreeMap<String, S3BackendConfig>` — named S3-compatible backends (`[storage.s3.<name>]`):
  - `endpoint: Option<String>` (AWS default if `None`; custom URL for Backblaze B2, Cloudflare R2, MinIO)
  - `region: String` (default `"us-east-1"`)
  - `bucket: String` (required)
  - `prefix: Option<String>`
  - `priority: u16` (default `100`)
  - `mode: StorageMode` (default `Managed`; can be set `ReadOnly` for stream-only buckets)
  - `path_style: bool` (default `false`)
  - `access_key_id: Option<String>` & `secret_access_key: Option<String>` (overridable via `DSOT_S3_<NAME>_ACCESS_KEY_ID` / `DSOT_S3_<NAME>_SECRET_ACCESS_KEY`; redacted in `Debug` and `dsot config show`).

---

## Phase 2: 3-Layer File Domain Model & Additive Migration (`003_files.sql`)

**Modules:** `crates/core/src/model/`, `crates/core/src/storage/`

- Pure Rust domain types:
  - `AudioCodec` (lossless enum): `Flac`, `Mp3`, `Opus`, `Aac`, `OggVorbis`, `Wav`, `Alac`, `Custom(String)`.
  - `AudioAsset` (synced): `id`, `blake3` (64 lowercase hex chars), `recording_id: Option<EntityId>`, `codec`, `bitrate_kbps`, `sample_rate_hz`, `channels`, `duration_ms`, `byte_size`, `deleted`.
  - `BackendKind` (lossless enum): `Peer`, `S3`, `GoogleDrive`, `Custom(String)`.
  - `FileLocation` (synced): `id`, `asset_id`, `backend_kind`, `backend_ref`, `locator`, `deleted`.
  - Device-local types (not synced): `LocalFile` (`volume_name`, `rel_path`, `blake3`, `source: LocalFileSource` [`Volume` | `Cache`], `mtime_ms`, `byte_size`, `last_accessed_ms`), `FilePin` (`asset_id`, `pinned_at_ms`).
- Migration `crates/core/src/storage/sql/003_files.sql` (`schema_epoch` stays `1`):
  - Synced projection tables: `audio_assets`, `file_locations` (registered in `ProjectorRegistry`).
  - Device-local tables: `local_files` (`PRIMARY KEY (volume_name, rel_path)`), `file_pins` (`PRIMARY KEY (asset_id)`).
- Extend `LibraryService` with asset, location, `local_files`, and `file_pins` CRUD/query methods.

---

## Phase 3: Offline-First Audio Scanner & Tag Matcher (`crates/core/src/files/`)

- Add `lofty` and `walkdir` to workspace dependencies.
- Check each target volume's `StorageHealth` before scanning:
  - If `Unavailable` (missing path, missing `.dsot-volume` marker on a `managed` volume, or previously non-empty `read_only` volume now empty without `--force-prune`), skip cleanly with a warning and **do not prune** its rows.
- Walk healthy volumes read-only for audio extensions (`.flac`, `.mp3`, `.opus`, `.ogg`, `.m4a`, `.aac`, `.wav`):
  - Skip unchanged files matching `(volume_name, rel_path, mtime_ms, byte_size)`.
  - Stream-hash with `blake3`, probe audio properties & tags via `lofty`.
  - Upsert `local_files(source = Volume)`, `AudioAsset` (dedup by `blake3`), and—when `volume.advertise_to_peers` is true—`FileLocation(Peer, own_endpoint_id, blake3)`.
  - Offline linking priority: embedded MBID → ISRC → embedded tags (local `Artist`/`ReleaseGroup`/`Release`/`Recording`/`Track`) → untagged files queued into `InboxItem(kind = File)`.
- Prune genuinely missing files on healthy volumes: remove missing `local_files` rows; if no advertised local copy remains for that `blake3`, soft-delete this device's `Peer` `FileLocation`.

---

## Phase 4: `FileBackend` Trait, Health/Priority Fetcher, Blob Cache & `sync-to` (`crates/core/src/files/`)

- `StorageHealth` (`Available` | `Unavailable { reason }`) and `FileBackend` async trait (`kind`, `name`, `priority`, `mode`, `health`, `exists`, `download_to_writer`, `upload_from_path`, `delete`).
- `BlobCache` managing `<data_dir>/blobs/<aa>/<blake3>`:
  - `write_verified(expected_blake3, reader)` streams to temp file, hashes with `blake3`, rejects mismatch (deleting temp file), atomically renames into place, and records `local_files(volume_name = "_cache", source = Cache)`.
  - `prune(max_bytes)` evicts LRU unpinned `Cache` entries only (never touching `Volume` files or pinned assets).
- `LocalVolumeBackend` implementing `FileBackend` for any `[storage.local.<name>]` (with `.dsot-volume` marker containing a stable `volume_id` UUID on `managed` volumes, `layout` path rendering & filename sanitization).
- Comment-preserving `remap_local_volume(config_path, volume_name, new_path)` (using `toml_edit`): verifies `new_path` exists and matches any expected `.dsot-volume` `volume_id` (preventing accidental remapping onto the wrong USB drive), then updates only `storage.local.<volume>.path` in `config.toml` without disturbing user comments or formatting.
- `FileFetcher`: resolves any `AudioAsset` across all healthy sources sorted by ascending **`priority`** (local volumes, cache, paired peers, S3).
- `sync_to_storage(store, cache, target_backend, selector, delete_orphans)`:
  - Refuses `read_only` backends and `Peer`s.
  - Resolves each selected asset (`--pinned`, `--artist`, `--release`, `--all`) via `FileFetcher`, writes/uploads missing copies to `target_backend` (skipping already-present `blake3` copies), updates `local_files` (for local volumes) or synced `FileLocation` (for S3), and optionally deletes unselected/orphaned copies when `--delete` is set.

---

## Phase 5: Peer-to-Peer Blob Transfer via `iroh-blobs` (`crates/core/src/network/blobs.rs`)

- Integrate `iroh-blobs` (or verified BLAKE3 streaming on `/dsot/blobs/1` if version constraints require—documenting any deviation in `m2/index.md`) onto `DsotNode`'s `Endpoint` / `Router`.
- Enforce paired-peer authorization (`paired_devices`, non-deleted) on every incoming blob request.
- Serve files directly from healthy local volumes (in priority order) or `<data_dir>/blobs/` without duplicating user music folders; if a file only lives on a currently unavailable volume, return `BlobNotAvailable` cleanly.
- Implement `IrohPeerBackend` (`mode = ReadOnly`, `priority = config.network.peer_priority`) for `FileFetcher`.

---

## Phase 6: S3-Compatible Cloud Backend (`crates/core/src/files/s3.rs`)

- Implement `S3Backend` (`FileBackend`) supporting AWS S3, Backblaze B2, Cloudflare R2, and MinIO (`endpoint`, `region`, `bucket`, `prefix`, `path_style`, `mode`, `priority`, SigV4 auth).
- `health()` checks credentials present (and lightweight reachability when probed).
- Object keys follow `<prefix><blake3[0..2]>/<blake3>`; uploads record synced `FileLocation(S3, backend_name, object_key)`; downloads verify BLAKE3 via `BlobCache::write_verified`.
- 100% offline integration tests against a local mock HTTP server (`PUT`, `GET`, `HEAD`, `DELETE`, `404`, hash mismatch, `read_only` refusal).

---

## Phase 7: CLI Digital File & Storage Commands (`apps/cli/src/commands/file/`)

- `dsot storage status` — lists all configured local volumes, blob cache, peer transport, and S3 backends with their `priority`, `mode`, and live `health()`.
- `dsot storage remap <VOLUME> <NEW_PATH>` — reassigns a local volume's mount path/drive letter (`D:/` → `Z:/`) in `config.toml` (comment-preserving via `toml_edit`, verifying `.dsot-volume` `volume_id` when present) with zero re-hashing or DB migration.
- `dsot file scan [VOLUME...] [--force-prune]` — scans healthy configured volumes (or specific volume names).
- `dsot file list [--recording <ID>] [--local-only] [--pinned]`
- `dsot file show <ASSET_ID>` — audio properties, BLAKE3, local volume/cache paths, pin status, and synced `FileLocation`s.
- `dsot file fetch <ASSET_ID> [--peer <DEVICE>] [--addr <IP:PORT>] [--backend <NAME>]` — fetches into managed cache (or local default volume) following priority order.
- `dsot file pin <ASSET_ID>` / `dsot file unpin <ASSET_ID>`
- `dsot file upload <ASSET_ID> --to <STORAGE>` / `dsot file remove-copy <ASSET_ID> --from <STORAGE>`
- `dsot file sync-to <STORAGE> [--pinned | --artist <ID> | --release <ID> | --all] [--delete]` — organizes/mirrors files to any `managed` local volume (default music folder, external HDD, MP3 player) or `managed` S3 bucket.
- `dsot file cache status` / `dsot file cache prune [--max-bytes <N>]`

---

## Verification Matrix

1. **Additive mixed-version sync (M1 ↔ M2):** M2 writes `AudioAsset` + `FileLocation`; M1-projector store relays them intact and converges to identical `root_hash`.
2. **Health & unmounted-volume safety:** Scanning when a volume path is missing or an empty read-only mountpoint reports `Unavailable` and preserves all existing `local_files` + `Peer` locations.
3. **Priority resolution:** `FileFetcher` prefers lower-priority-number healthy storages (e.g., local volume `10` → cache `20` → peer `50` → S3 `100`), automatically falling through when a higher-priority backend is `Unavailable`.
4. **Offline scanner & linking:** Generated audio fixtures link by MBID, ISRC, or tags; untagged files queue into `InboxItem(File)`; unchanged files skip re-hashing; genuinely deleted files on a healthy volume are pruned.
5. **Cache integrity & eviction:** Corrupted bytes fail BLAKE3 check with no partial file; `cache prune` evicts oldest unpinned cache entries only and never touches volume files or pinned assets.
6. **Unified `sync-to` & `read_only` guard:** `sync-to` mirrors selected assets onto both a `managed` local volume (with rendered `layout` paths) and a mock `managed` S3 bucket, supports `--delete`, and refuses `read_only` storages.
7. **Live offline two-node `iroh-blobs` & CLI E2E:** Node A scans a test audio file, syncs metadata to Node B, Node B fetches/pins over Iroh and verifies byte-exact match; unpaired peers are rejected.

---

## Task Breakdown ([work/tasks/m2/index.md](../tasks/m2/index.md))

Tasks live under `work/tasks/m2/` (see [index.md](../tasks/m2/index.md) for implementor instructions, status tracking, and the spec deviations log):

1. `001-dogfood-polish-and-storage-config.md` — OS hostname fallback, quieter `iroh::protocol` logs, default local volume, `[storage.local.*]`, `[storage.s3.*]`, priorities, modes, and secret redaction.
2. `002-file-domain-model-and-migration.md` — `AudioAsset`, `FileLocation`, `LocalFile`, `FilePin`, migration `003_files.sql`, projectors, `LibraryService` file APIs, and M1 ↔ M2 sync test.
3. `003-offline-audio-scanner.md` — `lofty` + `walkdir` scanner, `StorageHealth` unmounted-volume guard, BLAKE3 streaming hash, offline MBID/ISRC/tag linking, and safe pruning.
4. `004-backend-trait-cache-and-local-volumes.md` — `StorageHealth`, `FileBackend` trait, `BlobCache` (BLAKE3 verification, pins, LRU eviction), `LocalVolumeBackend` (`.dsot-volume` marker, `layout` rendering), and priority-ordered `FileFetcher`.
5. `005-iroh-blobs-p2p-transfer.md` — `iroh-blobs` on `DsotNode`, paired-peer auth, zero-duplication serving across healthy volumes + cache, `IrohPeerBackend`, and offline two-node test.
6. `006-s3-storage-backend.md` — S3-compatible `S3Backend` (`health`, `mode`, `priority`, SigV4, custom endpoint/path-style) + offline mock HTTP server tests.
7. `007-sync-to-and-copy-management.md` — Unified `sync_to_storage`, `upload_asset`, and `remove_copy` working across `managed` local volumes (default folder, external HDD, MP3 player) and `managed` S3 buckets, with `read_only` enforcement tests.
8. `008-cli-storage-scan-and-cache.md` — `dsot storage status`, `dsot file scan`, `list`, `show`, `pin`, `unpin`, `cache status`, `cache prune` + CLI tests.
9. `009-cli-file-transfer-sync-to-and-e2e.md` — `dsot file fetch`, `upload`, `remove-copy`, `sync-to`, blob serving in `dsot serve`, and offline two-CLI-node E2E test.
