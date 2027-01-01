# ADR 002: Layered, Resilient Device Configuration (`bakunin_config`)

- **Status:** Accepted
- **Date:** 2026-12-29

## Context

DSOT runs across heterogeneous personal devices: interactive CLI machines, always-on headless home servers/NAS nodes (where config is commonly edited by hand in `nano` or `vim`), and future desktop/mobile apps.

Configuration must satisfy four practical requirements:
1. **Human-editable TOML** with layered overrides (defaults → config file → `--config` → `DSOT_*` environment variables).
2. **Resilience to schema changes and typos:** Adding new config keys in a release must never break existing TOML files, and a single mistyped value on a headless server should not discard every other valid setting in the file.
3. **Runtime untyped access:** Keep access to the merged raw configuration tree so forward-compatible/unknown keys or diagnostic tooling can inspect values without failing typed parsing.
4. **Clear separation between device-local settings and synced library data** so local paths, cache limits, and cloud credentials never leak into or conflict inside the synced database.

In `main`, `dsot_config` wrapped `bakunin_config` in its own crate, searched the current working directory automatically, and fell back to `T::default()` for the *entire* config struct whenever `inner.deserialize::<T>()` failed on any single field.

## Decision

### 1. Module Inside `dsot-core`, Backed by `bakunin_config`

Configuration lives in `crates/core/src/config/` (part of `dsot-core`, not a separate crate) using `bakunin_config` for multi-layer TOML + environment loading and runtime `bakunin_config::Value` inspection.

### 2. Deterministic Layering & Discovery (No CWD Auto-Search)

Layers are merged in increasing priority:
1. **Built-in defaults** (in-memory base layer)
2. **OS config file** (`<os_config_dir>/dsot/config.toml` resolved via `sysdirs`, e.g., `$XDG_CONFIG_HOME/dsot/config.toml` on Linux)
3. **Explicit `--config <path>` file** (when provided via CLI or `ConfigOptions`)
4. **Environment variables** prefixed with `DSOT_`

We intentionally **do not** auto-search the current working directory so running `dsot` from arbitrary folders on a server or workstation produces predictable behavior.

### 3. Per-Field Resilient Extraction + Strict Validation Mode

To avoid the all-or-nothing fallback bug from `main`:
- **Startup (lenient per-field):** Extract typed fields individually from the merged `bakunin_config::Value` tree.
  - Missing fields silently use their documented defaults.
  - A field with an invalid type or out-of-range value logs a clear warning naming the exact key path (e.g., `log.level`) and falls back to the default **for that field only**, preserving every other valid setting.
  - Unknown keys in the TOML file log a `WARN` (catching typos like `log_levle`) without failing startup, and remain readable via `config.get_raw("path.to.key")`.
  - TOML syntax errors (unparseable file) are surfaced clearly with the file path and parse error rather than silently ignored.
- **Explicit check (`dsot config check`):** Validates syntax, unknown keys, and every typed field strictly, returning a non-zero exit code with actionable diagnostics—intended for verifying manual `nano`/`vim` edits on a server.

### 4. Device-Local vs. Synced Settings Boundary

- **Device-local (`config.toml` + `DSOT_*` — never synced):**
  - `data_dir` (SQLite DB path, Iroh device secret key, local caches)
  - `device.name` (human-friendly device label, defaulting to hostname)
  - `log.level`, `log.file`
  - `network.enabled`, `network.lazy`, `network.headless` (always-on home node behavior), `network.relay_urls` (optional list of self-hosted `iroh-relay` URLs; defaults to Iroh's public relays when empty), `network.relay_enabled` (set to `false` for LAN-only operation without relays or public address lookup)
  - `catalog.deezer.base_url`, `catalog.discogs.base_url` (see ADR 006); the variables of single catalogs leave out `CATALOG`, such as `DSOT_DISCOGS_TOKEN`
  - `http.*`: the HTTP API and web interface of `dsot serve` (see ADR 007). Passwords and tokens are not part of it; they are in `<data_dir>/http_auth.json`
  - `storage.*` local volumes, cache limits, and S3 credentials (see ADR 004); `no_metadata` per storage (see ADR 005)
- **Synced library state (SQLite `sync_cells` — synced across paired devices):**
  - Library metadata, paired device registry (`EndpointId` + label), catalog entities, inbox items, playlists, and library-wide preferences.

**Library-wide settings (amended 2027-01-01, Milestone 18):** `playback.*`, `catalog.providers`, `catalog.deezer.enabled`, `catalog.discogs.enabled`, `catalog.discogs.token`, `musicbrainz.*`, and `github.*` were device-local at first. They now live in the synced table `library_settings`, one row per key with its value as JSON:

- The precedence is `DSOT_*` variable → synced value → `config.toml` → default. `config.toml` stays a fallback for settings that nobody shared yet. Empty variables count as not set for this purpose.
- The id of a row is a UUIDv5 of its key, so that all devices write to the same row and the last change wins. New shared settings need no migration.
- User interfaces write these keys to the library and all others to `config.toml`. A setting that is unset there has a row without a value, so that it does not come back from the `config.toml` of some device.
- The Discogs and GitHub tokens are the only credentials in `dsot.db`. They are shared on purpose, only with paired devices. The file is readable by its owner only. HTTP passwords, API tokens, and S3 credentials are still never synced.
- A synced value that this version cannot use is skipped with a warning.

## Consequences

### Positive
- Editing `config.toml` in `nano`/`vim` is safe: one bad value never nukes unrelated settings, typos produce warnings, and `dsot config check` gives strict verification on demand.
- Retains `bakunin_config`'s familiar layered model and runtime `Value` access without spinning up an extra workspace crate.
- Eliminates surprising CWD config shadowing on servers.
- Keeps local paths and future cloud credentials strictly isolated from P2P sync.

### Negative / Trade-offs
- Per-field extraction adds a small amount of explicit parsing code in `dsot-core::config` compared to a single `#[derive(Deserialize)]` call—worth it for per-field fault isolation and unknown-key diagnostics.
- `bakunin_config` cannot write files without losing comments. Changes made by programs therefore go through `ConfigEditor` (`config/edit.rs`), which edits the text with `toml_edit`, refuses changes that would make a setting invalid, and keeps comments and unknown keys. It only writes the file: a `DSOT_*` variable still wins over what was changed.
