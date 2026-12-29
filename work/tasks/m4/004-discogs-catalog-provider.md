# Task 004: Discogs Catalog Provider (`crates/core/src/catalog/discogs.rs`)

- **Milestone Index:** [m4/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 004: Milestone 4 — Multi-Provider Catalog](../../plans/004-milestone-4-multi-provider-catalog.md) (Phase 4)
- **ADRs:** [ADR 006](../../../docs/adr/006-multi-provider-catalog-and-external-ids.md)
- **Depends On:** Tasks 001, 002

## Goal

Implement `DiscogsCatalogProvider` and its vinyl/multi-disc position & duration parser (`discogs_pos.rs`) inside `crates/core/src/catalog/`, authenticated via `Discogs token=<SECRET>`, rate-limited to 60 req/min with HTTP `429` retry, and verified 100% offline against a local mock HTTP server.

## Scope

### Files / Modules to Create or Modify
- `crates/core/src/catalog/discogs_pos.rs` — pure, thoroughly unit-tested parser for Discogs track positions (`"1"`, `"02"`, `"1-1"`, `"CD2-03"`, `"2.04"`, `"A1"`, `"A2"`, `"B1"`, `"C1"`, `"D2"`, `"AA1"`, etc.), heading/index filtering (`type_ != "track"`), and `"MM:SS"` / `"HH:MM:SS"` duration parsing (`""` → `None`).
- `crates/core/src/catalog/discogs.rs` (split DTOs into `discogs/types.rs` if approaching 300 prod lines) — `DiscogsCatalogProvider` implementing `CatalogProvider` (`name = "discogs"`), `is_configured(&self) -> bool`, `Authorization: Discogs token=<SECRET>` + `User-Agent` header, 60 req/min pacing (`1050ms`) + `Retry-After` / HTTP `429` backoff, configurable `base_url` (default `"https://api.discogs.com"`).
- `crates/core/src/catalog/mod.rs` — export `DiscogsCatalogProvider`.
- `crates/core/tests/catalog_discogs.rs` — offline mock-HTTP-server tests (`tokio::net::TcpListener`).

### Explicit Non-Goals
- Do **not** create a separate `crates/discogs` workspace crate.
- Do **not** implement Discogs OAuth1 or user Collection/Wantlist APIs (future collector milestone).
- Do **not** require live Discogs credentials in `cargo test`.

## Design Requirements

1. **Authentication & Unconfigured Behavior:**
   - Send `User-Agent: dsot/<CORE_VERSION> (+https://github.com/Davidblkx/dsot)` (or configured contact) on every request.
   - Send `Authorization: Discogs token=<token>` when `token` is configured; never log the token!
   - If `token` is `None`, `is_configured()` returns `false` and `search_releases` returns a clear error naming `DSOT_DISCOGS_TOKEN` / `[catalog.discogs].token`.
2. **Endpoints & Mapping:**
   - `search_releases(query)`: `GET <base_url>/database/search?type=release&release_title=...&artist=...&per_page=...`.
     - Discogs search `title` is often `"Artist - Album Title"`; split cleanly into `artist` and `title` when `" - "` is present.
   - `lookup_release(external_id)`: `GET <base_url>/releases/<id>`:
     - Maps `id` → `external_id`, `master_id` → `release_group.external_id` (falling back to `release:{id}` when absent), `title`, `artists[0]` (stripping Discogs disambiguation suffixes like `" (2)"` from artist names cleanly!), `released` / `year` → `release_date`, `labels[0].name` → `label`, `formats` → `format` (e.g. `"Vinyl"`, `"CD"`), first `identifiers` entry with `type == "Barcode"` → `barcode`, and `tracklist` via `discogs_pos.rs`.
3. **Track Position & Duration Parser (`discogs_pos.rs`):**
   - Skip entries where `type_` is `"heading"` or `"index"` (keep `"track"` or empty `type_`).
   - Vinyl sides: `A`/`B` → disc 1, `C`/`D` → disc 2, `E`/`F` → disc 3, etc., assigning sequential track numbers `1, 2, 3, ...` per disc across sides (`A1, A2, B1, B2` → disc 1 positions `1, 2, 3, 4`!).
   - Disc-prefixed numeric (`1-1`, `CD2-03`, `2.04`) → `(disc, position)`.
   - Plain numeric (`"1"`, `"02"`) or missing position → `(1, sequential)`.
   - Durations: `"3:45"` → `Some(225_000)`, `"1:02:03"` → `Some(3_723_000)`, `""` or invalid → `None`.

## Acceptance Criteria & Edge Cases

- [ ] Unit tests in `discogs_pos.rs` verify vinyl (`A1/A2/B1/B2`, `C1/D1`), multi-disc (`CD1-1/CD2-1`, `1-01/2-01`), plain numeric, heading skipping, and `"MM:SS"` / `"HH:MM:SS"` / `""` durations.
- [ ] Offline mock-server tests verify `Authorization: Discogs token=...` and `User-Agent` headers are sent, search & release lookup map barcodes/labels/formats/artists (stripping `" (2)"` suffix)/tracklists, and `save_catalog_release` persists idempotently.
- [ ] HTTP `429` with `Retry-After` retries automatically and succeeds; missing token fails cleanly with actionable hint and `is_configured() == false`.

## Verification

```bash
cargo test -p dsot-core --test catalog_discogs
cargo clippy --workspace --all-targets -- -D warnings
```
