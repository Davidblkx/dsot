# ADR 006: Multi-Provider Catalog Orchestration (Deezer, Discogs, MusicBrainz) and Synced External IDs

- **Status:** Accepted
- **Date:** 2026-12-29

## Context

Milestone 3 introduced the provider-agnostic `CatalogProvider` trait (`crates/core/src/catalog/`) with `MusicBrainzCatalogProvider` as its first backend. In real-world usage, relying solely on MusicBrainz has two major limitations:
1. **Rate limiting & HTTP 509 storms:** MusicBrainz enforces 1 req/sec and frequently returns HTTP 503/509 under load, slowing down bulk folder imports.
2. **Catalog coverage gaps:** Mainstream digital releases are faster and cleaner to fetch from **Deezer** (free, zero-auth, ~50 req/5s, with UPC barcodes, ISRCs, labels, and exact durations), while vinyl, regional pressings, and underground physical editions have unmatched coverage on **Discogs** (which also lays the foundation for DSOT's future physical-collection features).

Additionally, DSOT's catalog tables currently store only `mbid: Option<Mbid>`. Importing from Deezer or Discogs requires storing arbitrary provider IDs so re-imports stay idempotent and a single entity can link to multiple external catalogs simultaneously (e.g., both a MusicBrainz MBID and a Discogs release ID).

## Decision

### 1. Synced `external_ids` Table (`005_external_ids.sql`, `schema_epoch = 1`)

Add a generic synced child table `external_ids` in additive migration `005_external_ids.sql` (keeping `schema_epoch = 1` so M1–M3 devices continue syncing cleanly):

- `ExternalId`:
  - `id: EntityId`
  - `entity_kind: EntityKind` (lossless enum: `Artist`, `ReleaseGroup`, `Release`, `Recording`, `Track`, `Custom(String)`)
  - `entity_id: EntityId`
  - `provider: String` (lowercase provider identifier: `"musicbrainz"`, `"deezer"`, `"discogs"`, …)
  - `external_id: String` (provider-scoped ID, e.g. `"302127"`, `"249504"`, or MBID string)
  - `deleted: bool`
- Existing `mbid` columns on domain tables remain untouched for full backward compatibility.
- `save_catalog_release` deduplicates entities by `mbid` (when present) **and** by `(entity_kind, provider, external_id)` in `external_ids`, and records the provider's external IDs alongside any MBIDs.

### 2. Concrete Providers Inside `crates/core/src/catalog/`

Following the workspace simplicity invariant (no unnecessary crate sprawl), implement both new providers directly inside `crates/core/src/catalog/` over workspace `reqwest`, each with its own rate limiter, retry/backoff, and configurable `base_url` for 100% offline mock-HTTP testing:

- **Deezer (`catalog/deezer.rs`, provider `"deezer"`):**
  - Public unauthenticated endpoints (`/search/album`, `/album/{id}`).
  - Pacing (~120ms min interval), retries on HTTP `429`/`5xx` and Deezer JSON quota error (`error.code == 4`).
  - Maps UPC (`barcode`), `label`, `release_date`, `record_type` (`album`/`single`/`ep`/`compile` → `ReleaseGroupType`), track `disk_number`, `track_position`, `duration` (seconds → ms), and `isrc` (when present).
- **Discogs (`catalog/discogs.rs`, provider `"discogs"`):**
  - Endpoints `/database/search?type=release` and `/releases/{id}`.
  - Authenticated via `Authorization: Discogs token=<SECRET>` (stored using `config::Secret` with `***` redaction and `DSOT_DISCOGS_TOKEN` env override) + configured `User-Agent`.
  - Respects 60 req/min rate limits (`1050ms` pacing + `X-Discogs-Ratelimit-Remaining` / HTTP `429` `Retry-After` backoff).
  - Parses physical track positions (`A1`, `B2`, `CD1-1`, `1-01`, `1`, skipping sub-headings/index tracks) and `"MM:SS"` durations cleanly into `(disc_number, position, duration_ms)`.
  - If no token is configured, Discogs is treated as unavailable in automatic fallback chains (never failing an import if other providers are available) and produces a clear setup hint if explicitly requested via `--provider discogs`.

### 3. Ordered Priority Fallback Chain (`[catalog]` Config)

Configure provider priority in `config.toml`:
```toml
[catalog]
providers = ["deezer", "musicbrainz", "discogs"]

[catalog.deezer]
enabled = true

[catalog.discogs]
enabled = true
# token = "..." # prefer DSOT_DISCOGS_TOKEN env var
```

- **Auto-import fallback order:**
  - If an album group carries an embedded `MusicBrainzReleaseId` and `"musicbrainz"` is enabled, try exact MusicBrainz lookup first.
  - Otherwise iterate `catalog.providers` in order, skipping disabled or unconfigured providers.
  - Stop on the first provider returning `MatchDecision::Matched`.
  - On `Unmatched`, `Ambiguous`, or `ProviderError` (e.g., MusicBrainz HTTP 509), preserve its top suggestions (tagged with `provider:external_id`) and automatically fall through to the next provider.
  - If no provider produces a confident match, route the album to `InboxItem` listing top suggestions across all tried providers (e.g., `deezer:302127`, `discogs:249504`, `musicbrainz:<uuid>`).
- **Explicit override:** `--provider <name>` restricts matching to a single provider; `--release-id <provider:id>` (or `--mbid <uuid>` as a MusicBrainz alias) targets a specific release directly.

### 4. Provider-Agnostic CLI (`dsot catalog`)

Add `dsot catalog {providers, search, import}` and `dsot file import --provider / --release-id`, keeping existing `dsot mb` and `--mbid` commands/flags as convenient backward-compatible aliases.

## Consequences

### Positive
- Bulk album imports default to fast, zero-auth Deezer first and automatically fall back to MusicBrainz and Discogs—making MusicBrainz 509 outages a non-event.
- Physical pressings (vinyl, CD, regional editions) match cleanly via Discogs and store their Discogs IDs for future physical-collection tracking.
- Generic synced `external_ids` supports any future metadata provider (e.g., Bandcamp manual links, iTunes, AcoustID) with zero further schema migrations.

### Negative / Trade-offs
- Discogs search requires the user to configure a free Personal Access Token (`DSOT_DISCOGS_TOKEN`); without it, Discogs is skipped cleanly.
- Cross-provider deduplication when the *same* album is imported once from Deezer and later from Discogs relies on barcode/normalized matching unless an entity already carries both IDs (explicit cross-linking / enrichment can be built cleanly on top of `external_ids`).
