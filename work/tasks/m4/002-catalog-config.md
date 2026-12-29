# Task 002: `[catalog]` Configuration (`providers`, `deezer`, `discogs`)

- **Milestone Index:** [m4/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 004: Milestone 4 — Multi-Provider Catalog](../../plans/004-milestone-4-multi-provider-catalog.md) (Phase 2)
- **ADRs:** [ADR 002](../../../docs/adr/002-configuration.md), [ADR 006](../../../docs/adr/006-multi-provider-catalog-and-external-ids.md)
- **Depends On:** None (can run in parallel with Task 001)

## Goal

Add the `[catalog]` configuration section (`catalog.providers`, `[catalog.deezer]`, `[catalog.discogs]` with `Secret`-redacted token and `DSOT_*` env overrides) to `dsot-core::config` following ADR 002's per-field fault isolation, unknown-key warnings, and strict `dsot config check`.

## Scope

### Files / Modules to Create or Modify
- `crates/core/src/config/catalog.rs` (new focused submodule to keep `extract.rs` & `mod.rs` small!) — `CatalogConfig`, `DeezerConfig`, `DiscogsConfig`, known provider validation (`"deezer"`, `"musicbrainz"`, `"discogs"`), per-field resilient extraction, and default tree helpers.
- `crates/core/src/config/mod.rs` — add `pub catalog: CatalogConfig` to `DsotConfig`, re-export `CatalogConfig`, `DeezerConfig`, `DiscogsConfig`.
- `crates/core/src/config/loader.rs`, `extract.rs`, `env.rs`, `template.rs` — wire `[catalog]` defaults, per-field extraction, `DSOT_*` env overrides, and commented `[catalog]` template snippet.
- `crates/core/src/config/tests.rs` (or `catalog.rs` tests) — unit tests for defaults, per-field fault isolation, env overrides, unknown provider warnings, and `Secret` redaction.
- `apps/cli/src/commands/config.rs` — display `[catalog]` settings cleanly in `dsot config show` (with `discogs.token` redacted as `***`).

### Explicit Non-Goals
- Do **not** remove or break existing `[musicbrainz]` (`contact`, `base_url`) config keys.
- Do **not** implement Deezer or Discogs HTTP clients yet (Tasks 003–004).

## Design Requirements

1. **`CatalogConfig` Defaults:**
   - `providers: Vec<String>` — default `vec!["deezer".into(), "musicbrainz".into(), "discogs".into()]`.
   - Normalize provider names to lowercase; deduplicate while preserving order; warn (`ConfigWarning::InvalidValue`) and skip any unrecognized provider name (valid names: `"deezer"`, `"musicbrainz"`, `"discogs"`).
2. **`DeezerConfig`:**
   - `enabled: bool` (default `true`).
   - `base_url: Option<String>` (default `None`; validated as `http://` or `https://` URL, stripping trailing `/`).
3. **`DiscogsConfig`:**
   - `enabled: bool` (default `true`).
   - `token: Option<Secret>` (default `None`; uses existing `config::Secret` so `Debug` and JSON serialization always emit `"***"`!).
   - `base_url: Option<String>` (default `None`; validated as `http://` or `https://` URL, stripping trailing `/`).
4. **Environment Overrides (`env.rs`):**
   - `DSOT_CATALOG_PROVIDERS` (comma-separated list)
   - `DSOT_DEEZER_ENABLED`, `DSOT_DEEZER_BASE_URL`
   - `DSOT_DISCOGS_ENABLED`, `DSOT_DISCOGS_TOKEN`, `DSOT_DISCOGS_BASE_URL`

## Acceptance Criteria & Edge Cases

- [ ] Default config has `catalog.providers == ["deezer", "musicbrainz", "discogs"]`, `deezer.enabled == true`, `discogs.enabled == true`, `discogs.token == None`.
- [ ] An invalid provider name (`providers = ["deezer", "bogus"]`) emits 1 `InvalidValue` warning and preserves `["deezer"]`.
- [ ] `DSOT_DISCOGS_TOKEN=secret123` populates `catalog.discogs.token`, and neither `Debug` nor `dsot config show` / `--json` ever prints `"secret123"`.
- [ ] `dsot config init` generates a template that passes `dsot config check` with 0 warnings.

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p dsot-cli -- config show
```
