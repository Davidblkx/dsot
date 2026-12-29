# Task 002: Comment-Preserving `ConfigEditor` (`crates/core/src/config/edit.rs`)

- **Milestone Index:** [work/tasks/m5/index.md](./index.md)
- **Parent Plan:** [Plan 005: Milestone 5](../../plans/005-milestone-5-server-api-and-foundations.md)
- **Depends On:** [Task 001](./001-dual-logging-and-http-config.md)

---

## Objective

Generalize Milestone 2's `toml_edit` updater (`crates/core/src/files/remap.rs`) into a reusable, comment-preserving `ConfigEditor` in `crates/core/src/config/edit.rs` so upcoming HTTP API, Web UI, and Desktop UI settings screens can safely edit `config.toml` without destroying hand-written `# comments` or writing broken configs. Refactor `remap_local_volume` to reuse `ConfigEditor`'s atomic writer.

---

## Files & Modules in Scope

- `crates/core/src/config/edit.rs` *(new)* — `ConfigEditor`, `ConfigPatch`, section patch structs, atomic file writer, and pre-write validation.
- `crates/core/src/config/mod.rs` — Export `pub mod edit;` and re-export key types (`ConfigEditor`, `ConfigPatch`, `ConfigEditResult`).
- `crates/core/src/files/remap.rs` — Reuse `config::edit::replace_file` (or shared atomic writer) to avoid duplicate temp-file/permission logic.

### Explicit Non-Goals

- Do **not** build HTTP endpoints or CLI commands for `ConfigEditor` yet (Task 005 wires `/api/v1/config`).
- Do **not** store passwords or HTTP auth tokens in `config.toml` (those belong in `<data_dir>/http_auth.json` in Task 003).

---

## Detailed Requirements

### 1. Structured `ConfigPatch` (`crates/core/src/config/edit.rs`)

Use `serde::Deserialize` with `#[serde(default)]` (and explicit clearable fields using `Option<Option<T>>` or a small `FieldPatch<T>` enum: `Unchanged`, `Set(T)`, `Clear`) so JSON/UI callers can distinguish "leave untouched" from "clear optional field":

```rust
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ConfigPatch {
    pub data_dir: Option<PathBuf>,
    pub device: Option<DevicePatch>,
    pub log: Option<LogPatch>,
    pub network: Option<NetworkPatch>,
    pub musicbrainz: Option<MusicBrainzPatch>,
    pub catalog: Option<CatalogPatch>,
    pub storage: Option<StoragePatch>,
    pub http: Option<HttpPatch>,
}
```

Support patching:
- `device`: `name`
- `log`: `level`, `file` (clearable)
- `network`: `enabled`, `lazy`, `headless`, `relay_enabled`, `relay_urls`, `peer_priority`
- `musicbrainz`: `contact` (clearable), `base_url` (clearable)
- `catalog`: `providers`, `deezer` (`enabled`, `base_url`), `discogs` (`enabled`, `base_url`, `token` — note: never overwrite a secret token with `"[REDACTED]"` if a UI sends back a redacted placeholder; only update when explicitly provided!)
- `storage`: `cache_max_mb`, `local` (upsert map of `name -> LocalVolumePatch` + `remove_local: Vec<String>`), `s3` (upsert map of `name -> S3BackendPatch` + `remove_s3: Vec<String>`)
- `http`: `enabled`, `bind`, `auth_required`, `secure_cookies`, `web_dir` (clearable), `web_release_url` (clearable)

### 2. Comment-Preserving Edit + Pre-Write Validation

`ConfigEditor::apply(config_path: &Path, patch: &ConfigPatch, data_dir_override: Option<PathBuf>) -> Result<ConfigLoadResult>`:
1. If `config_path` does not exist yet, start from `DEFAULT_CONFIG_TEMPLATE` (creating parent dirs on save). If it exists (following symlinks via `fs::canonicalize`), read its exact text.
2. Parse into `toml_edit::DocumentMut`.
3. Apply only the fields present in `patch`, preserving existing `Decor` (inline comments & whitespace) whenever updating an existing key.
4. **Validate before writing:** Parse the candidate TOML string through `config::load` (using a temp file or in-memory `ConfigLoadOptions` / helper) and **reject the patch** (returning `DsotError::InvalidInput` or a dedicated `ConfigValidation` error) if any `ConfigWarning::InvalidValue` is produced! Never write an invalid `config.toml` to disk.
5. Atomically write the validated TOML using `replace_file` (temp file in same dir, `0600` on Unix / preserving existing file permissions, `sync_all`, `rename`).
6. Return the freshly loaded `ConfigLoadResult` (config + any remaining warnings).

### 3. Redacted Serialization Safety

Verify that `DsotConfig` serialized to JSON (via `serde_json::to_value`) redacts all `Secret` fields (`discogs.token`, S3 `access_key`, S3 `secret_key`), so Task 005 can return `ConfigLoadResult.config` directly over HTTP without leaking credentials.

---

## Acceptance Criteria

- [ ] Updating nested keys (`device.name`, `log.level`, `log.file`, `http.bind`, `catalog.providers`) preserves unrelated `# comments` and blank lines in `config.toml`.
- [ ] Adding, updating, and removing `[storage.local.<name>]` and `[storage.s3.<name>]` entries works cleanly and preserves surrounding comments.
- [ ] Clearing an optional field (`log.file`, `http.web_dir`, `musicbrainz.contact`) removes the key cleanly.
- [ ] Submitting an invalid value (e.g., `http.bind = "not-an-addr"`) fails *before* touching `config.toml` on disk.
- [ ] `remap_local_volume` reuses the shared atomic `replace_file` helper and all existing remap tests pass.
- [ ] File size stays within ≤ 300 prod lines (split into `edit/mod.rs` + `edit/apply.rs` if needed!).

---

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```
