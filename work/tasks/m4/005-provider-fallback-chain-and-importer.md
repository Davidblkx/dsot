# Task 005: `ProviderChain` Fallback & Multi-Provider Importer Integration

- **Milestone Index:** [m4/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 004: Milestone 4 — Multi-Provider Catalog](../../plans/004-milestone-4-multi-provider-catalog.md) (Phase 5)
- **ADRs:** [ADR 005](../../../docs/adr/005-local-file-import-organization-and-tagging.md), [ADR 006](../../../docs/adr/006-multi-provider-catalog-and-external-ids.md)
- **Depends On:** Tasks 003, 004

## Goal

Wire `DeezerCatalogProvider`, `MusicBrainzCatalogProvider`, and `DiscogsCatalogProvider` into an ordered priority fallback `ProviderChain` (`crates/core/src/catalog/chain.rs`), update `files/importer/` to match through the chain, tag suggestions and imported results with their provider name, and support `--provider <name>` and `--release-id <provider:id>` (keeping `--mbid <uuid>` as an alias).

## Scope

### Files / Modules to Create or Modify
- `crates/core/src/catalog/chain.rs` — `ProviderStatus` (`name`, `enabled`, `available`, `reason`), `ProviderChain` (`from_config`, `providers()`, `get(name)`, `status()`, `parse_release_ref(input) -> (provider, id)`).
- `crates/core/src/catalog/mod.rs` — export `ProviderChain`, `ProviderStatus`, `parse_release_ref`.
- `crates/core/src/files/importer/score.rs` — add `pub provider: String` to `ScoredCandidate` and `MatchDecision::Matched`, and add `match_album_group_in_chain(group, chain, min_confidence)`.
- `crates/core/src/files/importer/pipeline.rs`, `commit.rs`, `named.rs`, `inbox.rs` — accept `&ProviderChain` (or optional single provider), persist via `save_catalog_release(library, &provider_name, &release)`, record `provider` on `ImportedAlbum`, support `explicit_release_id` as `<provider:id>` (or plain ID when `provider` is specified, and plain UUID defaulting to `"musicbrainz"` for `--mbid` backward compatibility!), and format inbox suggestions as `<provider>:<external_id>`.
- `crates/core/tests/file_importer_chain.rs` — offline integration tests with mock `CatalogProvider`s proving fallback behavior.

### Explicit Non-Goals
- Do **not** implement CLI commands yet (Task 006).
- Do **not** break existing M3 `file_importer_match` or `file_importer_pipeline` tests (update signatures cleanly if needed).

## Design Requirements

1. **`ProviderChain::from_config(config: &DsotConfig)`:**
   - Iterates `config.catalog.providers` in configured priority order (`["deezer", "musicbrainz", "discogs"]` by default).
   - Skips disabled providers (`enabled == false`) and unconfigured providers (e.g. Discogs without a token) while recording them accurately in `ProviderChain::status()` so `dsot catalog providers` can explain *why* a provider is inactive.
2. **Fallback Matching Rules (`match_album_group_in_chain`):**
   - If `group.release_mbid_hint` is `Some(mbid)` and `"musicbrainz"` is active in the chain, try MusicBrainz exact lookup first; if it matches, return `Matched { provider: "musicbrainz", .. }` immediately.
   - Otherwise iterate active providers in priority order:
     - First `MatchDecision::Matched` wins immediately!
     - On `Unmatched`, `Ambiguous`, or `ProviderError` (e.g., MusicBrainz HTTP 509): collect its `ScoredCandidate`s (each tagged with `provider`) and continue to the next provider.
   - If no provider matched: return `Unmatched` / `Ambiguous` with the merged top candidates sorted by score (or `ProviderError` if every active provider errored with zero candidates).
3. **`parse_release_ref`:**
   - `"deezer:302127"` → `("deezer", "302127")`
   - `"discogs:249504"` → `("discogs", "249504")`
   - `"musicbrainz:<uuid>"` or `"mb:<uuid>"` → `("musicbrainz", "<uuid>")`
   - Plain UUID without prefix when `--mbid` is used → `("musicbrainz", "<uuid>")`.

## Acceptance Criteria & Edge Cases

- [ ] Primary provider returns `ProviderError` (simulated 509) → chain automatically falls back to secondary provider and imports the album cleanly!
- [ ] Primary provider returns `Unmatched` → secondary provider returns `Matched` → album imports from secondary and `ImportedAlbum.provider` reflects the winning provider.
- [ ] All providers fail to match → `InboxItem` records top suggestions tagged as `<provider>:<external_id>`, and re-running `import_directory` with `explicit_release_id = Some("deezer:302127")` imports from Deezer and resolves the pending `InboxItem`.
- [ ] Unconfigured Discogs (no token) is skipped silently in automatic fallback without failing an import when Deezer/MusicBrainz succeeds.

## Verification

```bash
cargo test -p dsot-core --test file_importer_chain
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```
