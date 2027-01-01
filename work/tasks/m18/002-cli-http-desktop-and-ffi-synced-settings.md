# Task 002: CLI, HTTP API, Desktop & UniFFI Exposure for Synced Library Settings

- **Index:** [work/tasks/m18/index.md](./index.md)
- **Parent Plan:** [Plan 018](../../plans/018-milestone-18-network-synced-settings.md)
- **Depends On:** [Task 001](./001-synced-library-settings-schema-and-core.md)

## Scope

### In Scope
1. **CLI (`apps/cli/src/commands/config.rs`):**
   - When opening the data directory is possible (or in `dsot config show`), display effective synced library settings merged over `config.toml` (with a clear `(synced)` marker in human-readable output and structured fields in `--json`), keeping secrets redacted.
   - Ensure `dsot config check` continues validating `config.toml` cleanly without failing on missing synced keys.
2. **HTTP API (`apps/cli/src/http/config.rs` + `tests/`):**
   - `GET /api/v1/config` returns the updated `ConfigView` (effective values + synced/env-override metadata, tokens redacted).
   - `PATCH /api/v1/config` transparently persists synced fields to SQLite and local fields to `config.toml` (still behind `require_login`).
   - Add HTTP API test verifying patching synced Playback/Catalog/GitHub settings persists to SQLite without touching `config.toml`, and keeps tokens redacted.
3. **Desktop (Tauri) & UniFFI (`apps/desktop/src-tauri/`, `crates/ffi/`):**
   - Expose any new `ConfigView` fields cleanly in Desktop Tauri (`get_config` / `patch_config`) and UniFFI (`crates/ffi/src/config.rs`).
   - Add offline tests in `apps/desktop/src-tauri/tests/commands.rs` and `crates/ffi/tests/ffi_facade.rs` verifying synced settings round-trip and token redaction.

### Non-Goals
- Web/Desktop Svelte UI and Android Kotlin UI badges (Task 003).

## Acceptance Criteria & Edge Cases
- Patching only synced settings via HTTP/Desktop/FFI works even if `config.toml` does not exist yet or is read-only.
- Patching mixed local + synced settings in one `PATCH /api/v1/config` updates both cleanly and reports `restart_required` accurately (only for local fields that actually require a restart).
- `cargo clippy -p dsot-cli --no-default-features --all-targets -- -D warnings` passes cleanly.

## Verification Commands
```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p dsot-cli --no-default-features --all-targets -- -D warnings
cargo test --workspace
cargo clippy --locked --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
```
