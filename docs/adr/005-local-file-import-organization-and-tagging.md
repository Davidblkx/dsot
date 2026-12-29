# ADR 005: Automatic Album Import, Structured File Organization, and Opt-In Tag Writing

- **Status:** Accepted
- **Date:** 2026-12-29

## Context

Milestone 2 delivered read-only/managed storage volumes, offline audio scanning, `iroh-blobs` P2P transfer, S3 cloud storage, and `sync-to`. However, day-to-day local library management still has three gaps:

1. **Importing new folders (CD rips, Bandcamp downloads):** `dsot file scan` only indexes files already inside configured volumes using raw local tags; it does not group a folder of files into albums, match them against MusicBrainz by album name, track count, and track order, copy/move them into a structured managed volume, or route uncertain matches to the inbox for manual resolution.
2. **Restructuring existing managed volumes:** When catalog metadata is enriched (e.g., via MusicBrainz) or a volume's `layout` template changes, there is no `organize` operation to rename/move files in place and clean up empty directories.
3. **Writing tags back into audio files:** Collectors want DSOT's verified metadata and MusicBrainz IDs written into their managed audio files via `lofty`, but writing tags mutates file bytes and therefore changes the file's **BLAKE3 content hash** (the identity used by `AudioAsset`, `iroh-blobs`, and S3).
4. **Albumless recordings:** In Milestone 1–2, `Recording` linked to `Artist` only through `Track → Release → ReleaseGroup`, leaving standalone singles or untagged-album tracks unlinked from their artist (so `sync-to --artist` missed them).

## Decision

### 1. Metadata Read/Write Engine: `lofty`

Use **`lofty`** (pure Rust, already in workspace) for both reading and writing audio metadata across FLAC, MP3, Opus, Ogg Vorbis, M4A/MP4/ALAC/AAC, and WAV on all target platforms (Linux, macOS, Windows, ARM/Raspberry Pi, Android, iOS) with zero native C/C++ dependencies.

### 2. Opt-In Tag Writing & Safe BLAKE3 Identity Update

Because mutating embedded tags changes a file's BLAKE3 hash:
- **Tag writing is strictly opt-in** (`dsot file write-tags` or `dsot file import --write-tags`)—editing metadata in DSOT's SQLite database never silently rewrites audio files or triggers surprise S3/peer re-uploads.
- **Managed volumes only & `no_metadata` hash protection:**
  - Tag writing is refused with `StorageReadOnly` on any `read_only` volume.
  - Both `[storage.local.<name>]` and `[storage.s3.<name>]` support a `no_metadata: bool` option (default `false` on `managed` local volumes; default **`true`** on S3/cloud backends):
    - On a local volume with `no_metadata = true`, DSOT **never** writes embedded tags (`write-tags` and `import --write-tags` skip/refuse it), preserving original file bytes and BLAKE3 hashes.
    - If an `AudioAsset` already has a live synced `FileLocation` on any storage configured with `no_metadata = true` (e.g., an S3/future GDrive archive), `dsot file write-tags` skips mutating that asset (recording it in `skipped_no_metadata`) so its BLAKE3 hash is not invalidated—unless `--force` is explicitly passed.
  - Recommended collector workflow: run `dsot file import <dir> --write-tags` *before* uploading to S3; once uploaded to a `no_metadata = true` cloud bucket, the file's hash is protected against accidental churn.
- **Atomic write & re-hash:** Copy target file to a sibling temp file, write canonical DSOT tags (title, artist, album artist, album, track/disc numbers, release date/year, ISRC, barcode, label, and MBIDs) via `lofty`, stream-hash the new BLAKE3, atomically rename into place, and update `local_files`, `AudioAsset` (`blake3`, `byte_size`), and this device's `Peer` `FileLocation`.
- Existing cloud `FileLocation`s pointing to the old hash are preserved as historical copies or refreshed on the next `dsot file sync-to <s3>`.

### 3. Provider-Agnostic `CatalogProvider` & Automatic Album-Grouped Import Pipeline (`dsot file import`)

To avoid coupling the album importer to MusicBrainz (and to handle MusicBrainz's aggressive HTTP 509/503 rate limiting gracefully):
- **Provider-agnostic `CatalogProvider` trait (`crates/core/src/catalog/`):** Exposes `search_releases(album, artist, limit)` and `lookup_release(external_id)` returning canonical, provider-neutral `CatalogRelease` / `CatalogTrack` DTOs (carrying optional `mbid`, `isrc`, `barcode`, `label`, `release_date`, and tracks). `files/importer/` depends **only** on `CatalogProvider`, so future providers (Deezer, Discogs, local mirrors) plug straight into the same scorer and import pipeline without refactoring.
- **MusicBrainz HTTP 509/503/429 resilience:** `crates/music_brainz` uses conservative pacing (`1100ms`), automatic retry with `Retry-After` / exponential backoff (up to 3 retries on `429`/`503`/`509`), and supports an optional `musicbrainz.base_url` in `config.toml` for mirrors. If retries still exhaust during import, the affected album group is cleanly routed to `InboxItem` without aborting sibling albums.

Given any source directory (e.g., `~/Downloads/album/`):
1. **Probe:** Walk and probe all valid audio files using `AudioProbe` (`lofty` + BLAKE3).
2. **Group into album candidates:**
   - Group files with a non-empty embedded `album` tag by normalized `(album_artist or artist, album)`.
   - Fall back to grouping by **parent directory** when the `album` tag is missing (combining obvious `Disc N` / `CD N` sibling subdirectories when sharing an album tag or parent folder).
3. **Automatic release matching (via `CatalogProvider`):**
   - If files already carry a consistent embedded `MusicBrainzReleaseId`, look up that release directly via `CatalogProvider::lookup_release`.
   - Otherwise search releases by album title + artist via `CatalogProvider::search_releases` and score top candidates on:
     - **Track count match** (exact total track count across discs)
     - **Album title & artist similarity** (case/diacritic/punctuation normalized)
     - **Track order, title similarity, and duration alignment** (per-track matching by `(disc, position)`)
   - Accept automatically only when the top candidate clears the confidence threshold (default `0.85`) and is unambiguously ahead of every different album. Pressings of the same album (same release group, artist, and track list) do not compete: the one whose barcode or date the files name is used, else the earliest.
4. **Commit or Route to Inbox:**
   - **High-confidence match (or explicit `--mbid <RELEASE_MBID>` / `--as-is`):** Import/link catalog entities, copy (default) or move (`--move`) files into the target `managed` volume (default `"default"`) using its `layout` template, optionally write tags (`--write-tags`), and update `local_files` + `AudioAsset` + `FileLocation(Peer)`.
   - **Failed / ambiguous / unmatched group:** Leave source files untouched and create a pending `InboxItem` recording the folder path, track count, failure reason, and top candidate IDs (if any) so the user can inspect and manually import via `dsot file import <dir> --mbid <MBID>` or `--as-is`.

### 4. Structured Organization & Richer Layouts (`dsot file organize`)

- Extend `layout` templates with `{year}` (4-digit year from `release.release_date`), `{album_artist}`, and smart `{disc_prefix}` (renders `"{disc}-"` only when a release has more than one disc, empty string for single-disc releases; existing `{disc}` remains supported).
- `dsot file organize <volume> [--dry-run]` restructures files inside a `managed` volume to match current catalog metadata and `layout`, updating `local_files(volume_name, rel_path)` atomically without re-hashing, handling path collisions cleanly, and removing empty leftover directories inside the volume root.

### 5. Direct Artist Link on Recordings (`004_recording_artist.sql`, `schema_epoch = 1`)

Add an optional `artist_id BLOB` column to `recordings` in additive migration `004_recording_artist.sql` (`schema_epoch` remains `1`). `LibraryService::assets_of_artist(artist_id)` matches recordings linked either through `tracks → releases → release_groups.artist_id` **or** directly through `recordings.artist_id`, resolving Milestone 2's albumless-file limitation cleanly.

## Consequences

### Positive
- Drops a full folder of rips/downloads straight into an organized, MusicBrainz-matched library while safely routing ambiguous albums to the inbox instead of corrupting metadata.
- Keeps BLAKE3 content addressing intact and predictable—tag mutations are explicit, atomic, and restricted to `managed` volumes.
- `dsot file organize` lets users evolve their folder naming conventions or apply MusicBrainz enrichments cleanly without re-hashing.
- Albumless singles/tracks now link directly to their artist and work seamlessly with `sync-to --artist`.

### Negative / Trade-offs
- MusicBrainz matching is rate-limited to 1 req/sec per MusicBrainz etiquette, so importing a folder with dozens of unmatched albums will take a few seconds per album (mitigated by `--as-is` / `--offline` when offline and by exact embedded-MBID lookup when already tagged).
- Rewriting tags on an asset that was already uploaded to S3 changes its BLAKE3 hash; the S3 copy is refreshed on the next `dsot file sync-to <s3> --delete`.
