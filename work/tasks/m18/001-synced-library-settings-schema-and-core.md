# Task 001: Synced Library Settings Schema (`008_library_settings.sql`), CRDT Entity & Live Reload (`crates/core`)

- **Index:** [work/tasks/m18/index.md](./index.md)
- **Parent Plan:** [Plan 018](../../plans/018-milestone-18-network-synced-settings.md)
- **Depends On:** None

## Scope

### In Scope
1. **Additive SQLite migration (`crates/core/src/storage/sql/008_library_settings.sql` *(new)* + `migrations.rs`):**
   - Keep `schema_epoch = 1`!
   - `CREATE TABLE library_settings (seq INTEGER PRIMARY KEY, id BLOB NOT NULL UNIQUE, setting_key TEXT NOT NULL, value_json TEXT, deleted INTEGER NOT NULL DEFAULT 0) STRICT;`
   - `CREATE INDEX idx_library_settings_key ON library_settings (setting_key);`
2. **Deterministic-ID `LibrarySetting` model & CRDT projection (`crates/core/src/model/library_setting.rs` *(new)*, `storage/entities/`, `storage/projector.rs`):**
   - Deterministic `EntityId` helper (`LibrarySetting::id_for(key: &str) -> EntityId`) using UUIDv5 with a fixed DSOT namespace UUID so every device writes the same `row_id` for a given `setting_key`.
   - Define the synced setting keys:
     - `playback.queue_prune_min_duration_secs`, `playback.queue_prune_min_tracks`, `playback.queue_max_saved`
     - `catalog.providers`, `catalog.deezer.enabled`, `catalog.discogs.enabled`, `catalog.discogs.token`
     - `musicbrainz.contact`, `musicbrainz.base_url`
     - `github.token`, `github.repo`, `github.default_labels`, `github.base_url`
   - Register `EntityKind::LibrarySetting` and `library_settings` in `projector.rs`.
3. **Precedence engine & live reload (`crates/core/src/storage/settings.rs` *(new)*, `crates/core/src/config/`, `crates/core/src/app/{mod,config,auto_sync}.rs`):**
   - Track which synced setting keys were explicitly overridden by `DSOT_*` environment variables during `config::load` (so env vars always win over synced SQLite values).
   - Compute effective `DsotConfig` in `App`: `DSOT_*` env var > synced `library_settings` (SQLite) > `config.toml` fallback > built-in default.
   - Update `App::patch_config(patch)`:
     - Split incoming `ConfigPatch` into **synced fields** (Playback, Catalog, MusicBrainz, GitHub) and **local fields** (Device, Log, Network, Storage, HTTP).
     - Validate synced fields with the same rules as `ConfigEditor` (reject invalid URLs, unknown catalog providers, invalid repo format, etc. before persisting).
     - Write synced fields to `library_settings` in a single SQLite `Batch` (clearing a token writes `value_json = None` or `""` so all devices clear it cleanly).
     - Write local fields (if any in the patch) to `config.toml` via `ConfigEditor` (if only synced fields were patched, do NOT touch `config.toml`!).
     - Reload effective `DsotConfig` & `ProviderChain` immediately (`restart_required = false` for synced fields!) and notify `AutoSync`.
   - When `DsotNode` receives remote changes (`NodeEvent::SyncCompleted` / background watcher in `App`), refresh in-memory effective `DsotConfig` and `ProviderChain` automatically so remote devices pick up new queue pruning limits, catalog providers, Discogs/GitHub tokens, and MusicBrainz settings live without restarting!
   - Expose synced metadata on `ConfigView` (e.g. `synced_keys: Vec<String>` and `env_overridden_keys: Vec<String>` or similar clean fields) while keeping `discogs.token` and `github.token` redacted.

### Non-Goals
- Syncing S3 bucket configs or `http_auth.json`.
- CLI, HTTP, Desktop, FFI, or UI updates (Tasks 002 & 003).

## Acceptance Criteria & Edge Cases
- Concurrent edits to the same synced setting on two stores converge deterministically via LWW HLC with zero unique-constraint errors.
- **2-node Iroh test:** Device A patches `playback.queue_max_saved`, `catalog.providers`, and `github.repo` via `App::patch_config` (without touching `config.toml` on Device B); after sync, Device B's `App::config_view()` and effective runtime config immediately reflect the new values without restarting!
- `DSOT_*` env var on Device B overrides the synced SQLite value for that key while other synced keys still apply.
- Existing `config.toml` values still apply as fallback when no synced value exists yet.
- Raw `discogs.token` and `github.token` never appear in `ConfigView` JSON or logs.

## Verification Commands
```bash
cargo fmt --all --check
cargo clippy -p dsot-core --all-targets -- -D warnings
cargo test -p dsot-core
```
