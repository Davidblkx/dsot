# Plan 018: Milestone 18 — Network-Wide Synced Library Settings

- **Status:** Approved
- **Tasks:** [work/tasks/m18/index.md](../tasks/m18/index.md)
- **References:**
  - [ADR 001: Sync and Schema Evolution](../../docs/adr/001-sync-and-schema-evolution.md)
  - [ADR 002: Layered, Resilient Device Configuration](../../docs/adr/002-configuration.md)
  - [ADR 010: First-Party Persistent Queues, Playlists, and Fast Queue Sync](../../docs/adr/010-queues-and-playlists.md)

## Goal

Allow shared library-wide settings to sync automatically across all paired devices via DSOT's existing cell-level CRDT sync (`schema_epoch = 1`), while keeping hardware/server settings strictly device-local in `config.toml`:

### Synced Across All Paired Devices (`library_settings` in SQLite)
- **Playback / Queue Pruning:**
  - `playback.queue_prune_min_duration_secs`
  - `playback.queue_prune_min_tracks`
  - `playback.queue_max_saved`
- **Catalogs & MusicBrainz:**
  - `catalog.providers`
  - `catalog.deezer.enabled`
  - `catalog.discogs.enabled`
  - `catalog.discogs.token` *(personal API token; redacted in API views/logs, synced only over encrypted Iroh between paired devices)*
  - `musicbrainz.contact`
  - `musicbrainz.base_url`
- **GitHub Issue Reporting:**
  - `github.token` *(personal API token; redacted in API views/logs)*
  - `github.repo`
  - `github.default_labels`
  - `github.base_url`

### Strictly Device-Local (`config.toml` & `http_auth.json`)
- `data_dir`, `[device].name`, `[log]`, `[http]` (and `http_auth.json` passwords/API tokens), `[network]`, `[storage]` (local volumes, S3 buckets, cache, mirroring).

### Effective Precedence (Highest → Lowest)
1. **`DSOT_*` environment variable** (explicit local override, e.g. Docker / CI / testing)
2. **Synced `library_settings` in SQLite** (when set on any paired device)
3. **Local `config.toml`** (backward-compatible fallback for existing configs)
4. **Built-in default**

### Explicit Non-Goals
- Syncing S3 bucket configs (kept local because `auto_mirror` and `priority` differ per device).
- Syncing HTTP server passwords or Bearer API tokens (`http_auth.json` remains strictly device-local).
- Per-setting conflict history UI (standard cell-level LWW HLC handles concurrent edits automatically).

---

## Phase 1: Additive Schema (`008_library_settings.sql`), CRDT Sync & Resolution (`crates/core`)

**Modules:**
- `crates/core/src/storage/sql/008_library_settings.sql` *(new)* + `migrations.rs` + `projector.rs`
- `crates/core/src/model/library_setting.rs` *(new)* + `model/mod.rs`
- `crates/core/src/storage/settings.rs` *(new)* + `storage/entities/`
- `crates/core/src/config/` (track which fields were explicitly set via `DSOT_*` env vars so env overrides always win over SQLite!)
- `crates/core/src/app/{mod,config,auto_sync}.rs`

### 1.1 Deterministic-ID Key-Value Table (`008_library_settings.sql`)
```sql
CREATE TABLE library_settings (
    seq INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    setting_key TEXT NOT NULL,
    value_json TEXT,
    deleted INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX idx_library_settings_key ON library_settings (setting_key);
```
- **Deterministic `EntityId` per `setting_key`:** Derive each setting's `EntityId` deterministically (UUIDv5 from a fixed DSOT namespace UUID + `setting_key`). That guarantees every device writes to the **exact same `row_id`** for a given setting — concurrent edits on two devices converge cleanly via LWW HLC with zero unique-key collisions, and future synced settings need **zero SQLite migrations**!
- **Effective config resolution in `App`:**
  - `App` computes effective `DsotConfig` by overlaying synced `library_settings` onto the loaded `config.toml` while preserving any explicit `DSOT_*` env var overrides.
  - Whenever `NodeEvent::SyncCompleted` fires (remote device changed a synced setting!), `App` automatically reloads its in-memory effective `DsotConfig`, `ProviderChain` (catalogs + Discogs token + MusicBrainz), and GitHub config — **live, zero restart required**!
  - Whenever `App::patch_config(patch)` receives changes to any synced field:
    - Validates the new values using the same validation rules as `ConfigEditor` (rejecting invalid URLs, unknown providers, etc.).
    - Writes synced fields to `library_settings` in SQLite (and strips/does not require writing them to `config.toml`), while still writing any device-local fields in the same patch to `config.toml` via `ConfigEditor`.
    - Clearing a synced token (`token: Some("")`) writes `value_json = None` (or `""`) in `library_settings` so all devices clear it cleanly.
    - Reloads in-memory `ProviderChain` / effective config immediately and triggers auto-sync!
- **Security:** Never return raw `discogs.token` or `github.token` in `ConfigView` (continue exposing redacted/masked status booleans), and never log token values.

---

## Phase 2: CLI, HTTP API, Desktop & UniFFI Exposure

**Modules:**
- `apps/cli/src/commands/config.rs` (show effective synced settings in `dsot config show`, with `(synced)` indicator; add `dsot config set-shared <KEY> <VALUE>` / `unset-shared <KEY>` or let `dsot config` inspect synced values cleanly)
- `apps/cli/src/http/config.rs`, `apps/desktop/src-tauri/src/commands/config.rs`, `crates/ffi/src/config.rs`
- Because `App::config_view()` and `App::patch_config()` are already the single source of truth across HTTP, Desktop, and UniFFI:
  - `ConfigView` returns the effective merged values (env > synced > local > default) plus a `synced_keys: Vec<String>` (or boolean metadata) so UIs know which settings are network-synced (and whether an env var is currently overriding one).
  - Existing `PATCH /api/v1/config` / `patch_config` routes synced fields into SQLite and local fields into `config.toml` seamlessly!

---

## Phase 3: Web, Desktop & Android Settings UI + Docs

**Modules:** `apps/web/src/components/settings/`, `apps/android/app/src/main/java/pt/davidpires/dsot/ui/settings/`, `docs/`

- **Web & Desktop (`apps/web`):**
  - Add a clear **"Synced across devices"** badge on the **Playback**, **Catalogs**, and **GitHub** sections in Settings (and a brief hint that changing them applies to all paired devices automatically).
  - Note when an environment variable is overriding a synced setting on this device.
  - Refresh Settings view if a remote sync updates synced settings.
  - Vitest tests verifying synced badge rendering and `patchConfig` behavior for Playback, Catalogs, and GitHub.
- **Android (`apps/android`):**
  - Add the same **"Synced across devices"** badge/caption on **Playback**, **Catalogs**, and **GitHub** sections in `SettingsScreen.kt` / `SettingsSections.kt` / `PlaybackSection.kt` + unit tests.
- **Docs:** Update `docs/reference/configuration.md` and `docs/guide/sync.md` to explain which settings sync across devices vs. stay local, and the exact precedence (`DSOT_*` env > synced library settings > `config.toml` > defaults).

---

## Verification Matrix

1. **Core & Sync Tests:** `cargo test --workspace` proves migration `008_library_settings.sql`, deterministic UUIDv5 convergence when two devices edit the same setting concurrently, 2-node Iroh live reload (Device A sets `queue_max_saved` / `catalog.providers` / `discogs.token` → Device B syncs and immediately uses the new values without restart!), env-var override precedence, `config.toml` fallback, and token redaction.
2. **CLI, HTTP API, Desktop & FFI:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, headless `dsot-cli --no-default-features`, `cargo test --workspace`, `cargo clippy/test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml`.
3. **Web & Android:** `npm --prefix apps/web run check && test && build`, `cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug`.
4. **Docs:** Zero broken relative Markdown links across `docs/`.

---

## Proposed Task Breakdown (`work/tasks/m18/` — After Plan Approval)

1. `001-synced-library-settings-schema-and-core.md` — Migration `008_library_settings.sql`, deterministic UUIDv5 `LibrarySetting` CRDT entity, precedence engine (`env > synced > config.toml > default`), live reload on `App::patch_config` & `NodeEvent::SyncCompleted`, and 2-node Iroh sync tests.
2. `002-cli-http-desktop-and-ffi-synced-settings.md` — `ConfigView` effective/synced metadata, `dsot config show` synced indicators, CLI/HTTP/Desktop/FFI tests verifying synced Playback/Catalog/GitHub settings & token redaction.
3. `003-web-desktop-android-ui-and-docs.md` — "Synced across devices" badges & env-override notes on Playback, Catalogs, and GitHub in Web/Desktop & Android Settings, Vitest + Android unit tests, and `docs/` updates.
