# Task 004: Provider-Agnostic `CatalogProvider` & MusicBrainz HTTP 509/503 Backoff

- **Milestone Index:** [m3/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 003: Milestone 3 — Local File Management](../../plans/003-milestone-3-local-file-management.md) (Phase 4.0)
- **ADRs:** [ADR 002](../../../docs/adr/002-configuration.md), [ADR 005](../../../docs/adr/005-local-file-import-organization-and-tagging.md)
- **Depends On:** Task 001

## Goal

Introduce the provider-agnostic `CatalogProvider` trait and canonical `CatalogRelease` DTOs in `crates/core/src/catalog/` (so the album importer and scorer have zero hard coupling to `music_brainz`), implement `MusicBrainzCatalogProvider` + `save_catalog_release`, and harden `crates/music_brainz` against HTTP `429` / `503` / `509` rate limiting with automatic backoff + configurable `musicbrainz.base_url`.

## Scope

### Files / Modules to Create or Modify
- `crates/music_brainz/src/utils/http.rs` — bump default pacing to `1100ms`, add configurable retry policy (`RetryPolicy`: up to 3 retries on HTTP `429`, `503`, `509` respecting numeric `Retry-After` header or exponential backoff `1.5s → 3s → 6s`), and support configurable `base_url` (default `"https://musicbrainz.org"` via `init_base_url` / `get_base_url`).
- `crates/music_brainz/src/operations/lookup.rs`, `search.rs`, `entities/genre.rs` — use `get_base_url()` instead of hardcoded `"https://musicbrainz.org"`.
- `crates/music_brainz/src/lib.rs` — export `init_base_url` (or `set_base_url` / client config helper) and add offline mock-HTTP-server tests for `509`/`503` retry + `Retry-After` + exhaustion error.
- `crates/core/src/config/mod.rs`, `extract.rs`, `env.rs`, `template.rs` — add optional `musicbrainz.base_url: Option<String>` (validated as `http://`/`https://` URL, `DSOT_MUSICBRAINZ_BASE_URL` env override).
- `crates/core/src/catalog/` (new module in `dsot-core`):
  - `mod.rs` — provider-neutral DTOs (`CatalogArtist`, `CatalogReleaseGroup`, `CatalogRelease`, `CatalogTrack`, `CatalogRecording`, `CatalogReleaseSummary`, `CatalogSearchQuery`) and async `CatalogProvider` trait (`name`, `search_releases`, `lookup_release`).
  - `persist.rs` — `save_catalog_release(library, &CatalogRelease) -> Result<PersistedRelease>` (persists Artist, ReleaseGroup, Release, Recordings, Tracks idempotently by `Mbid` when present, or normalized matching when `mbid` is `None`, and sets `recording.artist_id`!).
  - `musicbrainz.rs` — `MusicBrainzCatalogProvider` adapting `music_brainz` release search & lookup (`inc=recordings+artists+release-groups+labels`) into `CatalogRelease` DTOs.
- `crates/core/src/lib.rs` — export `pub mod catalog;`.

### Explicit Non-Goals
- Do **not** implement Deezer or Discogs HTTP clients in this task (M4).
- Do **not** implement album grouping, scoring, or `import_directory` yet (Tasks 005–006).

## Design Requirements

1. **`crates/music_brainz` Retry & Backoff:**
   - Retry transient rate-limit/overload statuses **`429`, `503`, `509`** up to 3 times.
   - If the response includes a numeric `Retry-After` header (seconds), sleep at least that duration (capped sensibly, e.g. 30s); otherwise sleep `1500ms * 2^attempt` (`1.5s`, `3s`, `6s`).
   - Do **not** retry `400`, `404`, or other non-transient 4xx errors.
   - Parameterize the retry backoff duration in internal helper so offline unit tests run in milliseconds with a local `tokio::net::TcpListener` mock server!
2. **Provider-Neutral `CatalogProvider`:**
   - `CatalogRelease`: `external_id: String`, `mbid: Option<Mbid>`, `title: String`, `artist: CatalogArtist`, `release_group: CatalogReleaseGroup`, `release_date: Option<String>`, `barcode: Option<String>`, `format: Option<String>`, `label: Option<String>`, `tracks: Vec<CatalogTrack>`.
   - `CatalogTrack`: `mbid: Option<Mbid>`, `disc_number: u32`, `position: u32`, `title: String`, `recording: CatalogRecording`.
   - `CatalogRecording`: `mbid: Option<Mbid>`, `title: String`, `duration_ms: Option<u64>`, `isrc: Option<String>`.
   - `CatalogProvider` uses `BoxFuture` (object-safe `Arc<dyn CatalogProvider>`) so multiple providers can be composed cleanly in M4.
3. **`save_catalog_release`:**
   - Persists the full graph into `LibraryService` (deduplicating by `Mbid` when present, preserving existing local `EntityId`s and non-empty fields), returning `PersistedRelease { artist, release_group, release, tracks: Vec<(Track, Recording)> }`.

## Acceptance Criteria & Edge Cases

- [ ] Offline mock-server test in `crates/music_brainz` proves HTTP `509` (twice) followed by `200` succeeds automatically; 4 consecutive `509`s return `MusicBrainzError::HttpStatus { status: 509, .. }`; `404` does not retry.
- [ ] `musicbrainz.base_url` parses from `config.toml` / `DSOT_MUSICBRAINZ_BASE_URL` and rejects invalid URLs with `ConfigWarning::InvalidValue`.
- [ ] `MusicBrainzCatalogProvider` converts fixture MusicBrainz release JSON into `CatalogRelease` cleanly, and `save_catalog_release` persists it idempotently (re-running does not duplicate entities).

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```
