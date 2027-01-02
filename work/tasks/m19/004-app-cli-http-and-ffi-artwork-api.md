# Task 004: `App` Artwork API, CLI (`dsot artwork`), HTTP REST API & UniFFI Bindings

- **Index:** [work/tasks/m19/index.md](./index.md)
- **Parent Plan:** [Plan 019](../../plans/019-milestone-19-artwork-backend.md)
- **Depends On:** [002-p2p-artwork-sync-and-s3-fallback.md](./002-p2p-artwork-sync-and-s3-fallback.md), [003-local-extraction-and-online-providers.md](./003-local-extraction-and-online-providers.md)

## Scope

### In Scope
1. **`App` Artwork Facade (`crates/core/src/app/artwork.rs` *(new)* + `app/mod.rs`):**
   - `get_artwork(kind, entity_id)` / `resolve_album_artwork(release_group_id)`
   - `artwork_path(blake3)` / `read_artwork_bytes(blake3)`
   - `set_artwork_from_bytes(kind, entity_id, bytes)` / `set_artwork_from_url(kind, entity_id, url)` / `set_artwork_from_hash(kind, entity_id, blake3)`
   - `remove_artwork(kind, entity_id)`
   - `list_artwork_candidates(kind, entity_id)`
   - `fetch_artwork(kind, entity_id, force)`
   - `fetch_missing_artwork(options, progress)` *(bulk backfill for releases and/or artists with `TaskProgress` reporting)*
   - `sync_missing_artwork()` & `prune_orphan_artwork()`
   - Ensure mutations notify `AutoSync` so new/updated artwork metadata syncs promptly to peers.
2. **CLI Commands (`apps/cli/src/commands/artwork.rs` *(new)* + `commands/mod.rs`, `main.rs`):**
   - `dsot artwork show <release|album|artist> <ID>`
   - `dsot artwork set <release|artist> <ID> (--file <PATH> | --url <URL> | --hash <BLAKE3>)`
   - `dsot artwork remove <release|artist> <ID>`
   - `dsot artwork candidates <release|artist> <ID>`
   - `dsot artwork fetch <release|artist> <ID> [--force]`
   - `dsot artwork fetch-missing [--releases] [--artists] [--limit N]`
   - `dsot artwork sync`
   - `dsot artwork prune`
   - Full `--json` output support on all subcommands.
3. **HTTP REST API (`apps/cli/src/http/artwork.rs` *(new)* + `http/mod.rs`, `http/albums.rs`, `http/artists.rs`, `http/editions.rs`):**
   - `GET /api/v1/artwork/{blake3}`:
     - Validates `blake3` format (`400` on invalid hash, `404` if missing locally).
     - Serves JPEG bytes with `Content-Type: image/jpeg`, `ETag: "{blake3}"`, `Cache-Control: public, max-age=31536000, immutable`.
     - Honors `If-None-Match` → `304 Not Modified`.
   - `GET /api/v1/releases/{id}/artwork` / `PUT` (raw image bytes with image `Content-Type` or JSON `{ url | blake3 }`) / `DELETE`
   - `GET /api/v1/releases/{id}/artwork/candidates`
   - `POST /api/v1/releases/{id}/artwork/fetch` (`{ force?: bool }`)
   - `GET /api/v1/artists/{id}/artwork` / `PUT` / `DELETE` / `GET .../candidates` / `POST .../fetch`
   - `POST /api/v1/artwork/fetch-missing` (runs as background `TaskManager` job)
   - `POST /api/v1/artwork/sync` & `POST /api/v1/artwork/prune`
   - Verify existing `/api/v1/albums`, `/api/v1/albums/{id}`, `/api/v1/releases/{id}`, `/api/v1/artists`, `/api/v1/artists/{id}` include `cover_blake3`, and virtual edition creation endpoint accepts optional `cover_choice`.
4. **UniFFI Bindings (`crates/ffi/src/artwork.rs` *(new)* + `ffi/src/{lib,app,records,albums,artists,editions}.rs`):**
   - Expose `FfiArtwork`, `FfiArtworkEntityKind`, `FfiArtworkCandidate`, `FfiArtworkFetchReport`, `FfiArtworkSyncReport`, `FfiArtworkPruneReport`, `FfiCoverChoice`.
   - Expose methods on `DsotApp`: `artwork_path`, `get_artwork`, `resolve_album_artwork`, `set_artwork_bytes`, `set_artwork_url`, `set_artwork_hash`, `remove_artwork`, `list_artwork_candidates`, `fetch_artwork`, `fetch_missing_artwork`, `sync_missing_artwork`, `prune_orphan_artwork`.
   - Add `cover_blake3: Option<String>` to `FfiAlbumSummary`, `FfiAlbumDetail`, `FfiEditionSummary`, `FfiArtistSummary`, `FfiArtistDetail` and optional `cover_choice` to virtual edition creation.
   - Keep `crates/ffi` and `dsot-cli --no-default-features` free of desktop audio deps.

### Non-Goals
- Web (`apps/web`), Desktop (`apps/desktop`), or Android (`apps/android`) UI changes.

## Acceptance Criteria & Edge Cases
- HTTP `GET /api/v1/artwork/{blake3}` returns `200` with `image/jpeg`, `ETag`, and `immutable` `Cache-Control`, returns `304` when `If-None-Match` matches, `400` on malformed hash, and `404` when not present.
- HTTP `PUT /api/v1/releases/{id}/artwork` works for raw image upload, JSON `{ "url": "..." }`, and JSON `{ "blake3": "..." }` (e.g. picking a sibling cover for a virtual edition); rejects oversized/corrupt images with `400`/`413`.
- HTTP `GET /api/v1/albums` and `/api/v1/artists` return `cover_blake3` accurately (including album resolution via `default_release_id`).
- CLI `dsot artwork set/show/candidates/remove/prune --json` work end-to-end.
- `dsot-ffi` compiles cleanly and unit tests cover artwork round-trip (`set_artwork_bytes` → `artwork_path` → `resolve_album_artwork` → `remove_artwork`).
- Full workspace verification passes with zero warnings.

## Verification Commands
```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p dsot-cli --no-default-features --all-targets -- -D warnings
cargo test --workspace
```
