# Plan 003: Milestone 3 — Solidifying Local File Management (Auto-Import, Organization, and Tag Writing)

- **Status:** Approved
- **References:**
  - [README.md](../../README.md) (North Star)
  - [ADR 001: Single-SQLite Storage, Cell-Level LWW Sync, and Schema Evolution](../../docs/adr/001-sync-and-schema-evolution.md)
  - [ADR 004: Digital Audio Files, Storage Volumes, Health/Priority Resolution, and Pluggable Backends](../../docs/adr/004-digital-files-and-storage-backends.md)
  - [ADR 005: Automatic Album Import, Structured File Organization, and Opt-In Tag Writing](../../docs/adr/005-local-file-import-organization-and-tagging.md)

## Goal

Solidify local music file management so DSOT is genuinely pleasant to organize a real personal library with: **automatically import folders of audio files (grouping by album with folder fallback, matching MusicBrainz releases by album name, track count, and track order, routing uncertain/failed groups to the inbox for manual import), organize existing `managed` volumes with richer `layout` templates, support opt-in `lofty` tag writing with safe BLAKE3 re-hashing, and link albumless recordings directly to their artist.**

### Definition of Done

1. `recordings` gains an optional `artist_id` column in additive migration `004_recording_artist.sql` (`schema_epoch = 1`), so standalone/albumless files link directly to their artist and are included by `dsot file sync-to --artist`.
2. `layout` templates support `{year}`, `{album_artist}`, and smart `{disc_prefix}` (omitting disc prefix for single-disc releases).
3. `dsot file organize <volume> [--dry-run]` restructures files inside any `managed` volume to match current catalog metadata and `layout`, updates `local_files` atomically without re-hashing, cleans up empty folders, and refuses `read_only` volumes.
4. `dsot file write-tags <asset_id | --release <id> | --volume <name>> [--force]` writes canonical DSOT metadata + MBIDs into files on `managed` volumes via `lofty`, atomically re-hashes BLAKE3, and updates `AudioAsset`, `local_files`, and `Peer` `FileLocation`—while respecting `no_metadata = true` on local volumes and cloud backends (`[storage.s3.*]` defaults to `no_metadata = true` so cloud-backed hashes are never accidentally churned unless `--force` is passed).
5. `dsot file import <dir> [--to <volume>] [--move | --copy] [--write-tags] [--dry-run] [--as-is] [--mbid <release_mbid>]` walks `<dir>`, groups files into album candidates (album tag → parent folder fallback), matches each group via the provider-agnostic `CatalogProvider` trait (`MusicBrainzCatalogProvider` with HTTP 429/503/509 backoff + optional `musicbrainz.base_url`), imports high-confidence matches into the target `managed` volume using its `layout`, and sends ambiguous/unmatched/failed groups to `InboxItem` with actionable details for manual import.

### Explicit Non-Goals (Deferred to Later Milestones)

- Audio playback, decoding (`symphonia`), queue management, or playlists (Milestone 4)
- Cover art fetching/embedding (can be added cleanly later on top of `lofty` tag writing)
- Interactive TUI/ncurses album-picker (CLI inbox + `--mbid` / `--as-is` keeps the workflow scriptable and testable first)
- Audio fingerprinting (AcoustID / Chromaprint)
- Local Unix socket IPC (`dsot.sock`) for live remapping while `dsot serve` runs

---

## Phase 1: Albumless Recordings Fix (`004_recording_artist.sql`, `schema_epoch = 1`)

**Modules:** `crates/core/src/model/recording.rs`, `crates/core/src/storage/`, `crates/core/src/files/matcher.rs`

- Add `pub artist_id: Option<EntityId>` to `Recording`.
- Additive migration `crates/core/src/storage/sql/004_recording_artist.sql`:
  ```sql
  ALTER TABLE recordings ADD COLUMN artist_id BLOB;
  CREATE INDEX idx_recordings_artist_id ON recordings (artist_id);
  ```
- Register `ColumnSpec::optional("artist_id", ColumnKind::Id)` on `Recording::COLUMNS` (keeping `SCHEMA_EPOCH = 1`).
- Update `LibraryService::assets_of_artist(artist_id)` to return assets whose recording is linked **either** via `tracks → releases → release_groups.artist_id` **or** directly via `recordings.artist_id` (deduplicated).
- Update `files/matcher.rs` so files with an artist tag and no album tag set `recording.artist_id = Some(artist.id)`.
- Add an additive mixed-version sync test proving M1/M2 stores relay `recordings.artist_id` cleanly.

---

## Phase 2: Richer `layout` Templates & `dsot file organize`

**Modules:** `crates/core/src/files/layout.rs`, `crates/core/src/files/organize.rs`

- Extend `LayoutMetadata` and `render_layout` with:
  - `{year}` — 4-digit year extracted from `release.release_date` (fallback `"0000"` or `"Unknown Year"`, configurable/clean).
  - `{album_artist}` — release group's artist name (fallback to recording's artist or `"Unknown Artist"`).
  - `{disc_prefix}` — `"{disc}-"` when the release has `max(disc_number) > 1`, else `""` (so single-disc albums render `01 - Title.flac` and multi-disc albums render `2-01 - Title.flac`).
  - Keep existing `{artist}`, `{album}`, `{disc}`, `{track}`, `{track:02}`, `{title}`, `{ext}` 100% backward compatible.
- Implement `organize_volume(storage, volume_name, OrganizeOptions { dry_run }) -> Result<OrganizeReport>`:
  - Enforces `StorageMode::Managed` and `StorageHealth::Available`.
  - Computes desired `rel_path` for every `local_files` row in `volume_name` from current catalog metadata + volume `layout`.
  - Skips files already at their desired `rel_path`; resolves collisions with ` [<blake3[..8]>]`.
  - On `dry_run = true`, returns the full `Vec<PlannedMove>` without touching disk or SQLite.
  - On `dry_run = false`, moves files atomically (handling case-only renames on case-insensitive filesystems via a temp path if needed!), updates `local_files(volume_name, rel_path)` in SQLite (zero re-hashing!), and prunes empty leftover parent directories inside the volume root (never deleting the volume root or `.dsot-volume`).

---

## Phase 3: Opt-In Tag Writing via `lofty` & `no_metadata` Protection (`crates/core/src/files/tags.rs`)

**Modules:** `crates/core/src/config/storage.rs`, `crates/core/src/config/storage/parse.rs`, `crates/core/src/files/tags.rs`, `crates/core/src/files/mod.rs`

- Add `no_metadata: bool` to `LocalVolumeConfig` (default `false`; always treated as `true` when `mode == ReadOnly`) and `S3BackendConfig` (default **`true`** so S3/cloud-backed assets are protected from accidental hash changes).
- Implement `write_asset_tags(storage, asset_id, TagWriteOptions { target_volume, force }) -> Result<TagWriteReport>`:
  - Resolves a local copy of `asset_id` living in a **`managed`** volume (if only in a `read_only` volume or cache, returns `StorageReadOnly` with a clear explanation).
  - Checks `no_metadata` protection:
    - If the target local volume has `no_metadata = true` → refuse/skip (`StorageNoMetadata`).
    - If `!force` and `asset_id` has any non-deleted `FileLocation` on a storage configured with `no_metadata = true` (e.g., an S3 bucket) → skip and report `skipped_no_metadata` so the cloud hash isn't invalidated!
  - Builds canonical tag snapshot from DSOT's SQLite catalog (`Artist`, `ReleaseGroup`, `Release`, `Recording`, `Track`):
    - Standard tags: `Title`, `Artist`, `AlbumArtist`, `Album`, `TrackNumber`, `TrackTotal`, `DiscNumber`, `DiscTotal`, `Year`/`RecordingDate`, `Isrc`, `Barcode`, `Label`.
    - MusicBrainz IDs (when present): `MusicBrainzRecordingId`, `MusicBrainzReleaseId`, `MusicBrainzReleaseGroupId`, `MusicBrainzArtistId`, `MusicBrainzTrackId`.
  - Writes safely via temp file:
    1. Copy original file to sibling temp file `<dir>/.<name>.dsot-tag.tmp`.
    2. Open with `lofty`, apply tags, save to temp file.
    3. Stream-hash temp file to compute `new_blake3` and `new_byte_size` (if unchanged, delete temp file and return `unchanged: true`).
    4. Atomically rename temp file over original path.
    5. In SQLite: update `local_files` (`blake3`, `mtime_ms`, `byte_size`), update `AudioAsset` (`blake3`, `byte_size`), and refresh this device's `Peer` `FileLocation` (removing the old hash's `Peer` location if no other local copy still holds the old hash).
- Offline unit/integration tests using generated FLAC/MP3/WAV fixtures proving tags round-trip via `lofty`, BLAKE3 updates cleanly in `AudioAsset` + `local_files`, `read_only` volumes are refused, and failed writes leave the original file untouched.

---

## Phase 4: Provider-Agnostic `CatalogProvider`, MusicBrainz Resilience & Album Importer

**Modules:** `crates/music_brainz/src/utils/http.rs`, `crates/core/src/catalog/`, `crates/core/src/files/importer/` (`mod.rs`, `group.rs`, `score.rs`, `pipeline.rs`)

- **4.0 Provider-Agnostic `CatalogProvider` & MusicBrainz Hardening:**
  - In `crates/music_brainz`:
    - Bump default request pacing to `1100ms` and add automatic retry with `Retry-After` header / exponential backoff (`1.5s → 3s → 6s`, max 3 retries) on HTTP `429`, `503`, and `509` (tested offline with a mock HTTP server!).
    - Support configuring an optional custom `base_url` (wired from `config.musicbrainz.base_url`, defaulting to `"https://musicbrainz.org"`).
  - In `crates/core/src/catalog/`:
    - Define provider-neutral DTOs (`CatalogArtist`, `CatalogReleaseGroup`, `CatalogRelease`, `CatalogTrack`, `CatalogRecording`, `CatalogReleaseSummary`) and async `CatalogProvider` trait (`name`, `search_releases`, `lookup_release`).
    - Implement `MusicBrainzCatalogProvider` adapting `music_brainz` responses into `CatalogRelease` DTOs, plus `save_catalog_release(library, &CatalogRelease)` so importing a matched release works identically for any future provider (Deezer, Discogs, etc.)!
- **4.1 Album Grouping (`group.rs`):**
  - Walk source directory (`walkdir`, skipping hidden files/symlinks) and probe all valid audio files via `AudioProbe`.
  - Group files into `AlbumGroup` candidates:
    - Files with non-empty `album` tag → grouped by normalized `(album_artist.or(artist), album)`.
    - Files without `album` tag → grouped by parent directory.
    - Multi-disc subfolder merging: if sibling folders named `Disc N` / `CD N` (case-insensitive) share a parent folder and have no conflicting album names, merge them into one `AlbumGroup` with inferred disc numbers.
  - Sort tracks within each `AlbumGroup` by `(disc_number, track_number, filename)`.
- **4.2 Provider-Agnostic Release Scoring (`score.rs`):**
  - Depends **only** on `CatalogProvider` and `CatalogRelease` (zero `music_brainz` imports!).
  - Scoring algorithm (`score_release(group, candidate) -> MatchCandidate`):
    - **Exact embedded `release_mbid`** (if consistent across the group) → direct `lookup_release`, score `1.0`.
    - Otherwise combine weighted signals into `[0.0, 1.0]`:
      - **Track count match** (0.30): exact match = 1.0; off by 1 = 0.3; off by >1 = 0.0 (strongest discriminator!).
      - **Album title similarity** (0.25): normalized Levenshtein/token similarity.
      - **Artist similarity** (0.15): normalized comparison against release/release-group artist credit.
      - **Track order & title/duration alignment** (0.30): pair each group track with the corresponding release track by `(disc, position)` (or sequential index if tags lack disc/track numbers), scoring normalized title similarity + duration match within ±3 seconds.
  - Accept automatically iff `best.score >= options.min_confidence` (default `0.85`) AND `(best.score - second_best.score) >= 0.05` (or single candidate). Candidates that are pressings of the same album do not count as second best; one of them is chosen by barcode, date, then earliest release.
- **4.3 Import Pipeline (`pipeline.rs`):**
  - `ImportOptions`: `target_volume` (default `"default"`), `mode: Copy | Move`, `write_tags: bool`, `dry_run: bool`, `as_is: bool`, `explicit_release_id: Option<String>`, `min_confidence: f32`, `offline: bool`.
  - For each `AlbumGroup`:
    - **Matched (auto or `--mbid`):**
      - Persist the matched `CatalogRelease` graph via `save_catalog_release`.
      - Map each probed file to its matched `Track` / `Recording`.
      - Copy (or move after verified copy) each file into `target_volume` using its rendered `layout` (skipping if the exact `blake3` is already in `target_volume`!).
      - If `write_tags == true` (and `target_volume.no_metadata == false`), write canonical tags + MBIDs to the copied file before final BLAKE3 indexing (avoiding double-writing!).
      - Upsert `AudioAsset`, `local_files(Volume)`, and `FileLocation(Peer)` (if `advertise_to_peers`).
      - Auto-resolve any pending `InboxItem` referencing this source folder!
    - **`--as-is` / `--offline`:**
      - Link/create local catalog entities from embedded tags (including `recording.artist_id` for albumless files) and copy/move into `target_volume`.
    - **Unmatched / ambiguous / rate-limited / failed provider lookup:**
      - Leave source files untouched.
      - Create a pending `InboxItem(kind = Release, content = ...)` (idempotent per folder path) containing the folder path, track count, reason (e.g., `"no confident match (best 0.62: <id>)"` or provider rate-limit error), and top suggested IDs so the user can manually finish with `dsot file import <folder> --mbid <ID>` or `--as-is`.

---

## Phase 5: CLI Commands (`apps/cli/src/commands/file/`)

- `dsot file import <DIR> [--to <VOLUME>] [--move] [--write-tags] [--dry-run] [--as-is] [--mbid <RELEASE_MBID>] [--min-confidence <0.0..1.0>]`
  - Prints a clear per-album summary (matched release + confidence score + files copied/moved, OR routed to inbox with reason & suggested MBIDs), plus `--json` output.
- `dsot file organize [VOLUME] [--dry-run]` (defaults to `"default"` volume)
  - Prints planned or executed moves and removed empty dirs, plus `--json` output.
- `dsot file write-tags (<ASSET_ID> | --release <RELEASE_ID> | --volume <VOLUME>) [--force]`
  - Writes canonical DSOT tags into managed local files, reports updated/unchanged/skipped (including `skipped_no_metadata`) counts, plus `--json` output.

---

## Verification Matrix

1. **Albumless recording artist link (`004_recording_artist.sql`):** Scanning or importing a file with artist + title and no album sets `recording.artist_id`, `sync-to --artist` includes it, and M1/M2 stores relay `recordings.artist_id` cleanly.
2. **Richer `layout` & `organize`:** `{year}`, `{album_artist}`, and `{disc_prefix}` render cleanly for single-disc vs multi-disc releases; `organize --dry-run` makes no changes; `organize` renames/moves files, updates `local_files` without re-hashing, removes empty directories, and refuses `read_only` volumes.
3. **Opt-in tag writing (`lofty`) & `no_metadata` protection:** `write_asset_tags` writes tags + MBIDs to FLAC/MP3/WAV fixtures, updates `AudioAsset.blake3` + `local_files` + `Peer` `FileLocation` atomically, refuses `read_only` volumes and `no_metadata = true` local volumes, skips assets backed by a `no_metadata = true` S3 location unless `--force` is set, and leaves original untouched on error.
4. **Album grouping:** Multi-album flat directory groups cleanly by album tag; untagged folder falls back to folder grouping; `Disc 1`/`Disc 2` subfolders merge into one album group.
5. **Offline MusicBrainz scoring & inbox routing:**
   - Exact track count + matching album/artist/track order scores ≥ 0.85 → auto-imports into target `managed` volume with `layout` (+ `--write-tags`).
   - Wrong track count or ambiguous close candidates → routed cleanly to `InboxItem` with source files untouched.
   - Re-running with `--mbid <MBID>` imports cleanly and marks the `InboxItem` as `Resolved`.
   - `--move` removes source files only after verified destination write; `--dry-run` touches nothing.
6. **End-to-end CLI tests (`apps/cli/tests/cli_m3_files.rs`):** Exercises `file import --as-is`, `file organize --dry-run` / `organize`, `file write-tags`, and `sync-to --artist` on an albumless track.

---

## Task Breakdown ([work/tasks/m3/index.md](../tasks/m3/index.md))

Tasks live under `work/tasks/m3/` (see [index.md](../tasks/m3/index.md) for implementor instructions, status tracking, and the spec deviations log):

1. `001-recording-artist-and-layout-enhancements.md` — Additive migration `004_recording_artist.sql`, `Recording::artist_id`, `assets_of_artist` update, matcher update, M1/M2 relay test, and `{year}` / `{album_artist}` / `{disc_prefix}` layout placeholders.
2. `002-organize-managed-volumes.md` — `organize_volume` (`--dry-run`, atomic moves, collision handling, empty-dir cleanup, `read_only` refusal) + unit/integration tests.
3. `003-opt-in-tag-writing.md` — `no_metadata` config option (default `false` on managed local volumes, `true` on S3), `lofty` tag writer (`write_asset_tags`, temp-file atomic write, BLAKE3 re-hash, `AudioAsset` + `local_files` + `Peer` location update, `read_only` & `no_metadata` guards) + FLAC/MP3/WAV tests.
4. `004-catalog-provider-and-mb-resilience.md` — Provider-agnostic `CatalogProvider` trait + canonical `CatalogRelease` DTOs + `save_catalog_release`, `MusicBrainzCatalogProvider`, `music_brainz` HTTP 429/503/509 backoff + `Retry-After` + `musicbrainz.base_url` config + offline mock-server tests.
5. `005-album-grouping-and-release-scoring.md` — `files/importer/group.rs` (album tag + folder fallback + multi-disc subfolder merging) and `files/importer/score.rs` (provider-agnostic track count/order/title/duration confidence scoring) + offline fixture tests.
6. `006-auto-import-pipeline-and-inbox.md` — `files/importer/pipeline.rs` (`import_directory`: copy/move, `--write-tags` respecting `no_metadata`, `--dry-run`, `--as-is`, `--mbid`, inbox routing & auto-resolution) + offline integration tests.
7. `007-cli-import-organize-and-write-tags.md` — `dsot file import`, `dsot file organize`, `dsot file write-tags` CLI commands (human + `--json`) + CLI integration tests.
