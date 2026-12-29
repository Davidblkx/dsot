# Plan 004: Milestone 4 — Multi-Provider Catalog Support (Deezer, Discogs, Fallback Chain, and External IDs)

- **Status:** Approved
- **References:**
  - [README.md](../../README.md) (North Star)
  - [ADR 001: Single-SQLite Storage, Cell-Level LWW Sync, and Schema Evolution](../../docs/adr/001-sync-and-schema-evolution.md)
  - [ADR 002: Layered, Resilient Device Configuration](../../docs/adr/002-configuration.md)
  - [ADR 005: Automatic Album Import, Structured File Organization, and Opt-In Tag Writing](../../docs/adr/005-local-file-import-organization-and-tagging.md)
  - [ADR 006: Multi-Provider Catalog Orchestration and Synced External IDs](../../docs/adr/006-multi-provider-catalog-and-external-ids.md)

## Goal

Eliminate single-provider dependence on MusicBrainz (and its HTTP 509 rate limits) by adding **Deezer** (fast, zero-auth) and **Discogs** (physical media & pressing coverage) as first-class `CatalogProvider` backends, persisting provider IDs in a synced **`external_ids`** table (`schema_epoch = 1`), orchestrating an **ordered priority fallback chain** (`["deezer", "musicbrainz", "discogs"]`), and exposing provider-agnostic **`dsot catalog`** CLI commands (while keeping `dsot mb` and `--mbid` working as aliases).

### Definition of Done

1. Additive migration `005_external_ids.sql` (`schema_epoch = 1`) adds the synced `external_ids` table so any catalog entity (`Artist`, `ReleaseGroup`, `Release`, `Recording`, `Track`) can carry IDs from MusicBrainz, Deezer, Discogs, or future providers, and re-importing from Deezer/Discogs is idempotent.
2. `[catalog]` configuration supports `catalog.providers` priority order, `[catalog.deezer]` (`enabled`, `base_url`), and `[catalog.discogs]` (`enabled`, `token` redacted via `Secret` + `DSOT_DISCOGS_TOKEN`, `base_url`), with per-field fault isolation and strict `dsot config check`.
3. `DeezerCatalogProvider` and `DiscogsCatalogProvider` implement `CatalogProvider` with proper rate limiting, retry/backoff, Discogs vinyl/multi-disc track-position & `"MM:SS"` duration parsing, and 100% offline mock-HTTP-server test suites.
4. `dsot file import` walks the configured fallback chain automatically (falling through cleanly on `Unmatched`, `Ambiguous`, `ProviderError`/509, or unconfigured token), supports `--provider <name>` and `--release-id <provider:id>` (keeping `--mbid <uuid>` as an alias), and tags inbox suggestions with `provider:external_id`.
5. `dsot catalog providers`, `dsot catalog search`, and `dsot catalog import` work across Deezer, MusicBrainz, and Discogs (human + `--json`), verified offline against local mock HTTP servers.

### Explicit Non-Goals (Deferred to Later Milestones)

- Audio playback, decoding (`symphonia`), queue management, or playlists
- Cover art downloading/embedding from Deezer/Discogs URLs
- Importing a user's personal Discogs Collection / Wantlist / physical copy grading (Milestone 5+ collector features, which will build directly on `external_ids` + `DiscogsCatalogProvider`)
- Spotify, iTunes, or AcoustID audio fingerprinting
- Automatic cross-provider entity merging across different providers

---

## Phase 1: Synced `external_ids` Table & Catalog Persistence (`005_external_ids.sql`)

**Modules:** `crates/core/src/model/external_id.rs`, `crates/core/src/storage/`, `crates/core/src/catalog/persist.rs`

- Pure Rust domain types:
  - `EntityKind` (lossless enum): `Artist`, `ReleaseGroup`, `Release`, `Recording`, `Track`, `Custom(String)`.
  - `ExternalId` (synced): `id: EntityId`, `entity_kind: EntityKind`, `entity_id: EntityId`, `provider: String`, `external_id: String`, `deleted: bool`.
- Migration `crates/core/src/storage/sql/005_external_ids.sql` (`schema_epoch = 1`):
  ```sql
  CREATE TABLE external_ids (
      seq         INTEGER PRIMARY KEY,
      id          BLOB NOT NULL UNIQUE,
      entity_kind TEXT NOT NULL,
      entity_id   BLOB NOT NULL,
      provider    TEXT NOT NULL,
      external_id TEXT NOT NULL,
      deleted     INTEGER NOT NULL DEFAULT 0
  ) STRICT;
  CREATE INDEX idx_external_ids_lookup ON external_ids (entity_kind, provider, external_id);
  CREATE INDEX idx_external_ids_entity ON external_ids (entity_kind, entity_id);
  ```
- Register `ExternalId` in `ProjectorRegistry` and add `LibraryService` helpers:
  - `find_by_external_id<E>(provider, external_id)`
  - `register_external_id(entity_kind, entity_id, provider, external_id)` (idempotent)
  - `external_ids_of(entity_kind, entity_id)`
- Update `CatalogArtist`, `CatalogReleaseGroup`, `CatalogRelease`, `CatalogRecording`, `CatalogTrack` to carry optional provider-scoped `external_id` alongside `mbid`, and update `save_catalog_release(library, provider_name, &CatalogRelease)` to deduplicate by `mbid` **and** `external_ids`, persisting all provider external IDs cleanly.
- Add mixed-version sync test proving M1–M3 stores relay `external_ids` cleanly.

---

## Phase 2: `[catalog]` Configuration (`crates/core/src/config/`)

**Modules:** `crates/core/src/config/`

- Add `CatalogConfig` to `DsotConfig`:
  - `providers: Vec<String>` — default `["deezer", "musicbrainz", "discogs"]` (validates known provider names; warns and skips unknown names).
  - `deezer: DeezerConfig` (`enabled: bool` default `true`, `base_url: Option<String>`).
  - `discogs: DiscogsConfig` (`enabled: bool` default `true`, `token: Option<Secret>`, `base_url: Option<String>`).
- Env overrides:
  - `DSOT_CATALOG_PROVIDERS` (comma-separated, e.g. `"deezer,musicbrainz,discogs"`)
  - `DSOT_DEEZER_ENABLED`, `DSOT_DEEZER_BASE_URL`
  - `DSOT_DISCOGS_ENABLED`, `DSOT_DISCOGS_TOKEN`, `DSOT_DISCOGS_BASE_URL`
- Redact `discogs.token` via `Secret` (`***`) in `Debug` and `dsot config show`; document commented `[catalog]` section in `dsot config init` template.

---

## Phase 3: Deezer Catalog Provider (`crates/core/src/catalog/deezer.rs`)

**Modules:** `crates/core/src/catalog/deezer.rs`

- Implement `DeezerCatalogProvider` for `CatalogProvider` (`name = "deezer"`):
  - `search_releases(query)`: `GET <base_url>/search/album?q=...&limit=...` (default `https://api.deezer.com`), mapping into `Vec<CatalogReleaseSummary>` (`external_id`, `title`, `artist`, `track_count`).
  - `lookup_release(id)`: `GET <base_url>/album/{id}`, mapping `upc` → `barcode`, `label`, `release_date`, `record_type` → `ReleaseGroupType`, `artist`, and `tracks.data` (`disk_number`, `track_position`, `title`, `duration * 1000`, `isrc` if present, per-track `artist`).
  - Pacing (~120ms min interval), 30s timeout, automatic retry on HTTP `429`/`5xx` and Deezer JSON quota error (`{"error": {"code": 4, ...}}`) with parameterized backoff for fast offline tests.
- 100% offline mock-HTTP-server tests covering search, lookup, multi-disc albums, quota retry, and 404 handling.

---

## Phase 4: Discogs Catalog Provider (`crates/core/src/catalog/discogs.rs`)

**Modules:** `crates/core/src/catalog/discogs.rs`, `crates/core/src/catalog/discogs_pos.rs`

- Implement `DiscogsCatalogProvider` for `CatalogProvider` (`name = "discogs"`):
  - `search_releases(query)`: `GET <base_url>/database/search?type=release&release_title=...&artist=...&per_page=...` (default `https://api.discogs.com`) with `Authorization: Discogs token=<SECRET>` and `User-Agent`.
  - `lookup_release(id)`: `GET <base_url>/releases/{id}` mapping `title`, `artists`, `master_id` (for `CatalogReleaseGroup` external ID!), `year`/`released`, `labels`, `formats`, `identifiers` (extracting `type == "Barcode"`), and `tracklist`.
  - Clean position & duration parser (`discogs_pos.rs`):
    - Filters out `type_ != "track"` (skips Discogs `"heading"` / `"index"` rows cleanly!).
    - Parses standard (`"1"`, `"02"`), disc-prefixed (`"1-1"`, `"CD2-03"`, `"2.04"`), and vinyl side positions (`"A1"`, `"A2"`, `"B1"` → sequential positions on disc 1, `"C1"`/`"D1"` → disc 2, etc.).
    - Parses `"MM:SS"` and `"HH:MM:SS"` duration strings into `Option<u64>` milliseconds (`""` → `None`).
  - Pacing (`1050ms`), 30s timeout, respects `X-Discogs-Ratelimit-Remaining` / HTTP `429` `Retry-After` backoff.
  - Exposes `is_configured(&self) -> bool` (false when token is missing so fallback chain skips Discogs cleanly without erroring!).
- 100% offline mock-HTTP-server tests + unit tests for every Discogs position/duration format.

---

## Phase 5: Multi-Provider Fallback Chain & Importer Integration (`crates/core/src/catalog/chain.rs`, `files/importer/`)

**Modules:** `crates/core/src/catalog/chain.rs`, `crates/core/src/files/importer/`

- Add `provider: String` to `ScoredCandidate` and `ImportedAlbum` so callers and inbox entries always know which provider matched or suggested each candidate (formatted as `<provider>:<external_id>`).
- Implement `ProviderChain` (ordered `Vec<Arc<dyn CatalogProvider>>` built from `DsotConfig::catalog`):
  - `match_album_group_in_chain(group, chain, min_confidence)`:
    - If `group.release_mbid_hint` is `Some` and `"musicbrainz"` is in the chain, try MusicBrainz direct lookup first.
    - Otherwise try each available provider in priority order:
      - First `MatchDecision::Matched` wins immediately!
      - `Unmatched`, `Ambiguous`, or `ProviderError` accumulates top suggestions (tagged with `provider`) and falls through to the next provider.
    - If none matched, returns combined top suggestions across tried providers (sorted by score) for `InboxItem`.
- Update `import_directory` to accept a `ProviderChain` (or single provider when `--provider` is specified) and support `--release-id <provider:id>` (plus `--mbid <uuid>` as alias for `musicbrainz:<uuid>`).

---

## Phase 6: Provider-Agnostic CLI (`apps/cli/src/commands/catalog.rs`, `file/import.rs`)

**Modules:** `apps/cli/src/commands/catalog.rs`, `apps/cli/src/commands/file/import.rs`, `apps/cli/src/commands/mb.rs`

- Add `dsot catalog`:
  - `dsot catalog providers` — lists configured providers in priority order with enabled/configured status.
  - `dsot catalog search [--provider <name>] <QUERY> [--artist <NAME>] [--limit N]` — searches releases (defaults to first available provider in `catalog.providers`).
  - `dsot catalog import <PROVIDER:ID>` (or `--provider <name> <ID>`) — imports a release directly into the local library via `save_catalog_release`.
- Update `dsot file import`:
  - Add `--provider <name>` (override fallback chain to one provider) and `--release-id <provider:id>` (keeping `--mbid <uuid>` as a MusicBrainz alias!).
  - Print which provider matched each album, and format inbox hints as `--release-id <provider:id>`.
- Keep `dsot mb search` / `dsot mb import` working identically as MusicBrainz shortcuts.

---

## Verification Matrix

1. **Synced `external_ids` (`005_external_ids.sql`):** CRUD, idempotent registration, `save_catalog_release` deduplication across Deezer & Discogs IDs, and M1–M3 mixed-version sync relay test.
2. **Config & secret redaction:** `[catalog]` defaults, per-field warnings on bad provider names/URLs, `DSOT_DISCOGS_TOKEN` override, and `***` redaction in `dsot config show`.
3. **Offline Deezer mock server:** Search, album lookup, UPC/label/duration/ISRC mapping, quota code `4` & HTTP `429` retry.
4. **Offline Discogs mock server + parser tests:** Auth header check, vinyl (`A1`/`B2`) & multi-disc (`CD2-03`) & heading-skipping tracklist parsing, `"MM:SS"` duration parsing, HTTP `429` retry, and missing-token skip.
5. **Fallback chain orchestration:**
   - Primary provider returns `ProviderError` (e.g., 509) → seamlessly falls back to secondary provider and imports!
   - Primary returns `Unmatched`, secondary returns `Matched` → imports from secondary!
   - All fail → `InboxItem` contains tagged suggestions (`deezer:...`, `discogs:...`), and re-running with `--release-id deezer:...` imports and auto-resolves the inbox item!
6. **End-to-end CLI tests (`apps/cli/tests/cli_m4_catalog.rs`):** Exercises `dsot catalog providers`, `dsot catalog search`, `dsot catalog import`, and `dsot file import` fallback across two local mock HTTP servers (Deezer + Discogs/MusicBrainz).

---

## Task Breakdown ([work/tasks/m4/index.md](../tasks/m4/index.md))

Tasks live under `work/tasks/m4/` (see [index.md](../tasks/m4/index.md) for implementor instructions, status tracking, and the spec deviations log):

1. `001-external-ids-and-catalog-persistence.md` — `EntityKind`, `ExternalId`, additive migration `005_external_ids.sql`, projector, `LibraryService` external-ID APIs, `save_catalog_release` external-ID deduplication, and M1–M3 relay test.
2. `002-catalog-config.md` — `[catalog]` config (`providers`, `deezer`, `discogs` with `Secret` token + env overrides, per-field validation, template, redaction).
3. `003-deezer-catalog-provider.md` — `DeezerCatalogProvider` (search, album lookup, pacing, HTTP 429/5xx & JSON quota code 4 retry) + offline mock-server tests.
4. `004-discogs-catalog-provider.md` — `DiscogsCatalogProvider` + `discogs_pos.rs` (auth, search, release lookup, vinyl/multi-disc position & duration parser, 429/rate-limit handling) + offline mock-server tests.
5. `005-provider-fallback-chain-and-importer.md` — `ProviderChain`, `match_album_group_in_chain`, `--provider` / `--release-id <provider:id>` support in `import_directory`, tagged inbox suggestions & auto-resolution + offline multi-provider fallback tests.
6. `006-cli-catalog-and-multi-provider-import.md` — `dsot catalog {providers, search, import}`, `dsot file import --provider / --release-id` (keeping `--mbid` & `dsot mb` aliases) + offline multi-server CLI E2E tests.
