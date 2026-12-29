# Task 001: Dual Console+File Logging (`fern`) and `[http]` Configuration

- **Milestone Index:** [work/tasks/m5/index.md](./index.md)
- **Parent Plan:** [Plan 005: Milestone 5](../../plans/005-milestone-5-server-api-and-foundations.md)

---

## Objective

1. Replace single-target `env_logger` with a shared `dsot_core::logging` module powered by `fern` so DSOT can log simultaneously to **console (stderr)** and an optional **append-mode log file** (`log.file`), while keeping `iroh::protocol=error` quiet by default.
2. Add the `[http]` configuration section (`HttpConfig`) to `DsotConfig`, including per-field validation, environment variable overrides, and updated `DEFAULT_CONFIG_TEMPLATE`.

---

## Files & Modules in Scope

- `Cargo.toml` — Add `fern` (e.g. `fern = "0.7"`) to `[workspace.dependencies]`; remove `env_logger` if no longer used anywhere.
- `crates/core/Cargo.toml` — Add `fern = { workspace = true }` (and `chrono` or lightweight UTC timestamp formatting via `std::time::SystemTime`—prefer zero extra deps or minimal formatting if `fern` doesn't pull `chrono`).
- `crates/core/src/lib.rs` — Export `pub mod logging;`.
- `crates/core/src/logging.rs` *(new)* — Dual console + file logger built on `fern`.
- `crates/core/src/config/http.rs` *(new)* — `HttpConfig` struct, defaults, and per-field extractor.
- `crates/core/src/config/mod.rs` — Add `pub http: HttpConfig` to `DsotConfig` and re-export `HttpConfig`.
- `crates/core/src/config/env.rs` — Add `DSOT_HTTP_*` environment overrides.
- `crates/core/src/config/loader.rs` — Wire `http` extraction and allowlist `"http"` as a known top-level key.
- `crates/core/src/config/template.rs` — Document `[http]` in `DEFAULT_CONFIG_TEMPLATE`.
- `apps/cli/Cargo.toml` — Remove `env_logger`.
- `apps/cli/src/context.rs` — Replace `init_logging` with `dsot_core::logging::init(...)`.

### Explicit Non-Goals

- Do **not** add `axum`, `argon2`, or any HTTP server implementation in this task.
- Do **not** implement `ConfigEditor` (that is Task 002).
- Do **not** change `log.level` enum variants or `bakunin_config` loading semantics.

---

## Detailed Requirements

### 1. Dual Logging (`crates/core/src/logging.rs`)

- Public API:
  ```rust
  pub struct LoggingOptions<'a> {
      pub level: LogLevel,
      pub file: Option<&'a Path>,
      pub console: bool,
  }

  /// Build a `fern::Dispatch` configured for DSOT. Separated from `init()` so
  /// unit tests can test formatting/file output without racing on the global logger.
  pub fn build_dispatch(options: LoggingOptions<'_>) -> Result<fern::Dispatch>;

  /// Install the global logger. Safe to ignore `SetLoggerError` if already initialized,
  /// or return a typed `DsotError` on I/O failure opening `options.file`.
  pub fn init(options: LoggingOptions<'_>) -> Result<()>;
  ```
- **Formatting:** Include timestamp, level, target, and message (e.g., `[2026-12-29T23:00:00Z INFO dsot_core::sync] ...`). Do not panic on `SystemTime::UNIX_EPOCH` edge cases.
- **Filtering:**
  - Default module levels: base `Warn`, `dsot = level`, `dsot_core = level`, `music_brainz = level`.
  - When `level` is not `Debug` or `Trace`, set `iroh::protocol = Error` (matching existing behavior).
  - If `RUST_LOG` is set in the environment, respect a simple `RUST_LOG` level override (e.g., `"debug"`, `"trace"`, or `"module=level,..."` parsed cleanly without pulling `env_logger`).
- **Dual targets:**
  - If `options.console` is `true`, chain `std::io::stderr()`.
  - If `options.file` is `Some(path)`: create parent directories (`create_dir_all`), open with `OpenOptions::new().create(true).append(true)`, and chain it alongside stderr (so BOTH console and file receive log lines!).
  - Return `DsotError::Io` (with path context) if the log file cannot be opened.

### 2. `[http]` Configuration (`crates/core/src/config/http.rs`)

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HttpConfig {
    pub enabled: bool,
    pub bind: String,
    pub auth_required: bool,
    pub secure_cookies: bool,
    pub web_dir: Option<PathBuf>,
    pub web_release_url: Option<String>,
}
```

- **Defaults:**
  - `enabled = false`
  - `bind = "127.0.0.1:8080".to_string()`
  - `auth_required = true`
  - `secure_cookies = false`
  - `web_dir = None` (helper method `HttpConfig::resolved_web_dir(&self, data_dir: &Path) -> PathBuf` returns `web_dir.clone().unwrap_or_else(|| data_dir.join("web"))`)
  - `web_release_url = None`
- **Per-field validation (ADR 002 resilient semantics):**
  - `http.bind` must parse as `std::net::SocketAddr`; if invalid, emit `ConfigWarning::InvalidValue { key: "http.bind", ... }` and fall back to `"127.0.0.1:8080"`.
  - `http.web_release_url`, if present and non-empty, must parse as `url::Url` with `http` or `https` scheme; if invalid, emit `ConfigWarning::InvalidValue` and fall back to `None`.
  - Unknown keys under `[http]` emit `ConfigWarning::UnknownKey`.
- **Environment variable overrides (`crates/core/src/config/env.rs`):**
  - `DSOT_HTTP_ENABLED`
  - `DSOT_HTTP_BIND`
  - `DSOT_HTTP_AUTH_REQUIRED`
  - `DSOT_HTTP_SECURE_COOKIES`
  - `DSOT_HTTP_WEB_DIR`
  - `DSOT_HTTP_WEB_RELEASE_URL`
- **Template (`crates/core/src/config/template.rs`):** Add a commented `[http]` section showing all fields and defaults; verify `DEFAULT_CONFIG_TEMPLATE` parses with zero warnings.

---

## Acceptance Criteria

- [ ] `dsot_core::logging::build_dispatch` and `init` work with console-only, file-only, and simultaneous console+file modes, creating missing parent directories for `log.file`.
- [ ] `apps/cli/src/context.rs` uses `dsot_core::logging::init` and `env_logger` is removed from dependencies.
- [ ] `DsotConfig.http` parses defaults, TOML values, and `DSOT_HTTP_*` env overrides cleanly; invalid `http.bind` or `http.web_release_url` produces a `ConfigWarning::InvalidValue` without discarding other fields.
- [ ] `DEFAULT_CONFIG_TEMPLATE` includes `[http]` and loads with zero warnings.
- [ ] All code hygiene limits (≤ 300 prod lines/file, ≤ 80 lines/fn, zero `unwrap`/`expect` in prod) pass.

---

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```
