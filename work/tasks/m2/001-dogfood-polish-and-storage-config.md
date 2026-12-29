# Task 001: Dogfood Polish & `[storage]` Configuration

- **Milestone Index:** [m2/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 002: Milestone 2 — Digital Files](../../plans/002-milestone-2-files.md) (Phases 0–1)
- **ADRs:** [ADR 002](../../../docs/adr/002-configuration.md), [ADR 004](../../../docs/adr/004-digital-files-and-storage-backends.md)
- **Depends On:** None

## Goal

Fold in the two Milestone 1 dogfood polish items (native OS hostname fallback and quieter `iroh::protocol` default CLI logging) and extend `dsot-core::config` with `[storage]` configuration: sane default local music volume, named `[storage.local.<name>]` volumes, managed cache settings, `network.peer_priority`, and `[storage.s3.<name>]` cloud backends with per-field fault isolation and secret redaction.

## Scope

### Files / Modules to Create or Modify
- `crates/core/src/config/mod.rs` — add `StorageMode` (`ReadOnly`, `Managed`), `StorageConfig`, `LocalVolumeConfig`, `S3BackendConfig` to `DsotConfig`, and `peer_priority: u16` to `NetworkConfig`.
- `crates/core/src/config/loader.rs` — OS hostname fallback (read `/etc/hostname` on Linux or `COMPUTERNAME` on Windows when `$HOSTNAME` is unset, keeping `ConfigLoadOptions::default()` hermetic for tests), plus default `"default"` local volume (`<sysdirs::audio_dir()>/dsot`, fallback `<data_dir>/music`).
- `crates/core/src/config/storage.rs` (new focused submodule to keep `extract.rs` small!) — per-field resilient extraction for `storage.cache_max_bytes`, `storage.cache_priority`, `storage.local.<name>.*`, and `storage.s3.<name>.*`, plus unknown-key warnings.
- `crates/core/src/config/extract.rs` — call `storage::apply(...)` and extract `network.peer_priority`.
- `crates/core/src/config/env.rs` — support `DSOT_STORAGE_CACHE_MAX_BYTES`, `DSOT_STORAGE_CACHE_PRIORITY`, `DSOT_NETWORK_PEER_PRIORITY`, and `DSOT_S3_<NAME>_ACCESS_KEY_ID` / `DSOT_S3_<NAME>_SECRET_ACCESS_KEY` (case-insensitive backend name match with `-` mapped to `_`).
- `crates/core/src/config/template.rs` — document commented `[storage]`, `[storage.local.example]`, and `[storage.s3.example]` snippets in `dsot config init`.
- `crates/core/src/config/tests.rs` — unit tests for defaults, per-field fault isolation, env overrides, and secret redaction.
- `apps/cli/src/main.rs` — filter `iroh::protocol=error` by default in `env_logger` unless `RUST_LOG` is explicitly set or `config.log.level` is `Debug`/`Trace`.
- `apps/cli/src/commands/config.rs` — redact `secret_access_key` (`"***"`) in `dsot config show` (both human and `--json`).

### Explicit Non-Goals
- Do **not** add SQLite tables, audio scanning, `toml_edit` remapping, or S3 HTTP calls in this task.
- Do **not** break any existing M1 config tests or CLI flags.

## Design Requirements

1. **`StorageConfig` & Default Volume:**
   - `cache_max_bytes: u64` — default `10 * 1024 * 1024 * 1024` (10 GiB).
   - `cache_priority: u16` — default `20`.
   - `local: BTreeMap<String, LocalVolumeConfig>` — seeded with `"default"`:
     - `path`: `sysdirs::audio_dir().map(|d| d.join("dsot")).unwrap_or_else(|| data_dir.join("music"))`.
     - `priority`: `10`.
     - `mode`: `StorageMode::Managed`.
     - `layout`: `"{artist}/{album}/{disc}-{track:02} - {title}.{ext}"`.
     - `advertise_to_peers`: `true`.
   - User-defined `[storage.local.<name>]` entries default to `priority = 10`, `mode = StorageMode::ReadOnly` (safe default so curated music folders are never mutated unless opted into `managed`), default `layout`, `advertise_to_peers = true`. Overriding `[storage.local.default]` merges onto the `"default"` volume cleanly.
   - Reserve `"_cache"` as an internal volume name (configuring `[storage.local._cache]` emits `ConfigWarning::InvalidValue` and skips it).
2. **`S3BackendConfig`:**
   - `endpoint: Option<String>` (must parse as `http://` or `https://` URL if present).
   - `region: String` (default `"us-east-1"`).
   - `bucket: String` (required; missing/empty warns and skips only that backend).
   - `prefix: Option<String>`.
   - `priority: u16` (default `100`).
   - `mode: StorageMode` (default `StorageMode::Managed`).
   - `path_style: bool` (default `false`).
   - `access_key_id: Option<String>`, `secret_access_key: Option<String>` (redacted in `Debug` and `dsot config show`).
3. **`NetworkConfig::peer_priority`:**
   - `u16`, default `50`.

## Acceptance Criteria & Edge Cases

- [ ] Default config includes `storage.local["default"]` with `mode == Managed` and `priority == 10`, `storage.cache_priority == 20`, `network.peer_priority == 50`.
- [ ] User-defined `[storage.local.archive]` defaults to `mode == ReadOnly`; invalid `path` or invalid `[storage.s3.broken]` emits a warning and skips only the broken entry while preserving valid entries.
- [ ] `DSOT_S3_B2_ARCHIVE_ACCESS_KEY_ID` / `DSOT_S3_B2_ARCHIVE_SECRET_ACCESS_KEY` override credentials for `storage.s3["b2-archive"]` without `UnknownKey` warnings.
- [ ] `dsot config show` and `dsot config show --json` never expose `secret_access_key` in plaintext.
- [ ] `dsot config init` produces a valid template that passes `dsot config check` with 0 warnings.

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p dsot-cli -- config show
```
