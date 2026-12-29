# Task 001: Device Configuration (`dsot-core::config` & `dsot config`)

- **Milestone Index:** [m1/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 001: Milestone 1 Foundation](../../plans/001-milestone-1-foundation.md) (Phase 1)
- **ADRs:** [ADR 002: Layered, Resilient Device Configuration](../../../docs/adr/002-configuration.md), [ADR 003: Runtime & Node Topology](../../../docs/adr/003-runtime-and-node-topology.md)
- **Depends On:** None

## Goal

Implement resilient, layered TOML + environment configuration inside `dsot-core::config` using `bakunin_config`, and expose `dsot config init | show | check` (plus global `--config` and `--data-dir` overrides) in `dsot-cli`.

## Scope

### Files / Modules to Create or Modify
- `Cargo.toml` — add `bakunin_config = "1.0.1"` and `sysdirs = "0.9"` (and `tempfile = "3"` as dev-dependency if helpful) to `[workspace.dependencies]`.
- `crates/core/Cargo.toml` — add `bakunin_config` and `sysdirs`.
- `crates/core/src/lib.rs` — export `pub mod config;`.
- `crates/core/src/error.rs` — add config error variants (`ConfigSyntax`, `ConfigIo`, `ConfigLoad`).
- `crates/core/src/config/` — new module:
  - `mod.rs` — `DsotConfig`, `DeviceConfig`, `LogConfig`, `LogLevel`, `NetworkConfig`, `MusicBrainzConfig`, `ConfigWarning`, `ConfigLoadOptions`, `ConfigLoadResult` (`config` + `warnings`).
  - `loader.rs` — layered loader (defaults → OS config path `<os_config_dir>/dsot/config.toml` → optional explicit `--config` path → `DSOT_*` env vars), per-field resilient extraction, unknown-key walker, raw `get_raw(path: &str)` lookup, and default TOML template generator.
- `apps/cli/src/main.rs` — add global `--config <PATH>` and `--data-dir <PATH>` flags and `dsot config {init, show, check}` subcommands.

### Explicit Non-Goals
- Do **not** create a separate `dsot_config` crate (keep inside `crates/core/src/config/`).
- Do **not** auto-search the current working directory for config files.
- Do **not** implement SQLite persistence or Iroh networking in this task.

## Design Requirements

1. **Typed Schema & Defaults:**
   - `data_dir: PathBuf` — defaults to `<sysdirs::data_dir()>/dsot` (fallback `./.dsot`).
   - `device.name: String` — defaults to `"dsot-device"` (or `HOSTNAME` env if non-empty).
   - `log.level: LogLevel` (`Trace`, `Debug`, `Info`, `Warn`, `Error`, case-insensitive; default `Info`).
   - `log.file: Option<PathBuf>` — default `None`.
   - `network.enabled: bool` — default `true`.
   - `network.lazy: bool` — default `false`.
   - `network.headless: bool` — default `false`.
   - `network.relay_urls: Vec<String>` — default `vec![]` (each entry must parse as an `http://` or `https://` URL; invalid entries emit a `ConfigWarning` and are skipped rather than discarding valid ones).
   - `musicbrainz.contact: Option<String>` — default `None`.
2. **Per-Field Fault Isolation (CRITICAL):**
   - Never call all-or-nothing `deserialize::<DsotConfig>()` as the only path.
   - Extract each field individually from the merged `bakunin_config::Value` tree.
   - Missing key → silently use default.
   - Wrong type or invalid value (e.g., `log.level = 123` or `log.level = "loud"`) → push `ConfigWarning::InvalidValue { key, reason }` and fall back to default **only for that field**.
   - Unknown key at any nesting level (e.g., `log.levle = "debug"`) → push `ConfigWarning::UnknownKey { key }` without failing startup.
   - Invalid TOML syntax in a config file → return `Err(DsotError::ConfigSyntax { .. })` with file path and parse detail.
3. **Raw Runtime Access:**
   - `DsotConfig::get_raw(&self, dot_path: &str) -> bakunin_config::Value` returns the merged runtime value (including unknown/future keys).
4. **CLI Commands:**
   - `dsot config init [--force]`: writes a clean, commented default `config.toml` at the target path (refuses to overwrite unless `--force`).
   - `dsot config show`: loads config (lenient), logs any warnings to stderr, and prints resolved configuration.
   - `dsot config check`: loads config and exits with non-zero status if there is a syntax error **or** any `ConfigWarning` (invalid value or unknown key), printing each diagnostic clearly.

## Acceptance Criteria & Edge Cases

- [ ] Loading with no config file on disk succeeds with defaults and 0 warnings.
- [ ] A config file with one invalid field (`log.level = 123`) produces 1 `InvalidValue` warning for `log.level`, uses `LogLevel::Info`, and **preserves** valid `data_dir` and `device.name` from the same file.
- [ ] A config file with an unknown key (`future_section.flag = true`) produces 1 `UnknownKey` warning, succeeds on load, and `config.get_raw("future_section.flag")` returns `true`.
- [ ] `DSOT_*` environment variables override file values; `--config` overrides the OS config file; `--data-dir` overrides `data_dir`.
- [ ] Invalid TOML syntax returns an explicit error instead of silently falling back to defaults.
- [ ] `dsot config check` exits 0 on valid config and non-zero on unknown keys, invalid field values, or syntax errors.

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p dsot-cli -- config show
```
