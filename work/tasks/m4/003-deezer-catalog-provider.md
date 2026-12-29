# Task 003: Deezer Catalog Provider (`crates/core/src/catalog/deezer.rs`)

- **Milestone Index:** [m4/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 004: Milestone 4 — Multi-Provider Catalog](../../plans/004-milestone-4-multi-provider-catalog.md) (Phase 3)
- **ADRs:** [ADR 006](../../../docs/adr/006-multi-provider-catalog-and-external-ids.md)
- **Depends On:** Tasks 001, 002

## Goal

Implement `DeezerCatalogProvider` inside `crates/core/src/catalog/` as a zero-auth, rate-limited, retry-resilient `CatalogProvider` over workspace `reqwest`, verified 100% offline against a local mock HTTP server.

## Scope

### Files / Modules to Create or Modify
- `crates/core/src/catalog/deezer.rs` (split DTOs into `deezer/types.rs` if approaching 300 prod lines) — `DeezerCatalogProvider` implementing `CatalogProvider` (`name = "deezer"`), pacing (~120ms), retry on HTTP `429`/`5xx` and Deezer JSON quota error (`error.code == 4`), configurable `base_url` (default `"https://api.deezer.com"`).
- `crates/core/src/catalog/mod.rs` — export `DeezerCatalogProvider`.
- `crates/core/tests/catalog_deezer.rs` — offline mock-HTTP-server tests (`tokio::net::TcpListener`).

### Explicit Non-Goals
- Do **not** create a separate `crates/deezer` workspace crate.
- Do **not** download or embed cover art images.
- Do **not** require live internet access in `cargo test`.

## Design Requirements

1. **Endpoints & Query Construction:**
   - `search_releases(query)`: `GET <base_url>/search/album?q=<encoded>&limit=<limit>` where `q` builds Deezer's query syntax (e.g. `artist:"..." album:"..."` when artist is present, else `album:"..."` or raw query, URL-encoded cleanly).
     - Maps `data[]` items into `CatalogReleaseSummary` (`external_id = id.to_string()`, `title`, `artist = artist.name`, `track_count = nb_tracks`, `release_date = None`).
   - `lookup_release(external_id)`: `GET <base_url>/album/<id>`:
     - Maps `id` → `external_id`, `title`, `upc` → `barcode`, `label`, `release_date`, `record_type` (`"album"` → `Album`, `"single"` → `Single`, `"ep"` → `Ep`, `"compile"` → `Album` or `Other`, else `Unknown`), `artist` (`id` → `external_id`, `name`), and `tracks.data[]` (`id` → `external_id`, `title`, `disk_number.unwrap_or(1)`, `track_position` or 1-based index, `duration * 1000` → `duration_ms`, optional `isrc`, and per-track `artist`).
2. **Rate Limiting & Error Resilience:**
   - 30s request timeout, `120ms` default pacing (configurable to `0ms` in tests).
   - Retry up to 3 times on HTTP `429`/`5xx` **and** on Deezer's HTTP-200 JSON quota error `{"error": {"code": 4, "message": "Quota limit exceeded"}}` with exponential backoff (parameterized for fast tests).
   - Deezer JSON error code `800` ("no data") or HTTP `404` maps cleanly to `DsotError::NotFound` / `CatalogProvider` error without retrying.

## Acceptance Criteria & Edge Cases

- [ ] Offline mock-server tests verify `search_releases` URL encoding and response mapping.
- [ ] Offline mock-server tests verify `lookup_release` maps `upc`, `label`, `release_date`, `record_type`, multi-disc `disk_number`/`track_position`, durations in ms, and per-track artists, and persists idempotently via `save_catalog_release`.
- [ ] Deezer JSON quota error (`code: 4`) followed by a valid album response retries automatically and succeeds.
- [ ] Non-existent album (`code: 800` / HTTP `404`) fails immediately without retrying.

## Verification

```bash
cargo test -p dsot-core --test catalog_deezer
cargo clippy --workspace --all-targets -- -D warnings
```
