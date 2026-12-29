# Task 003: Device-Local HTTP Auth Store, Setup Mode & `dsot http` CLI

- **Milestone Index:** [work/tasks/m5/index.md](./index.md)
- **Parent Plan:** [Plan 005: Milestone 5](../../plans/005-milestone-5-server-api-and-foundations.md)
- **Depends On:** [Task 001](./001-dual-logging-and-http-config.md)

---

## Objective

Implement single-owner HTTP authentication strictly outside SQLite (`<data_dir>/http_auth.json`, mode `0600`), supporting Argon2id passwords, first-run Web UI Setup Mode, in-memory sliding-TTL session cookies, BLAKE3-hashed Bearer API tokens, bind-safety checks, and `dsot http {set-password, token create/list/revoke}` CLI commands.

---

## Files & Modules in Scope

- `Cargo.toml` — Add `argon2 = "0.5"` (or latest 0.5.x with `std` feature) and `subtle = "2"` (constant-time comparison) to `[workspace.dependencies]`.
- `apps/cli/Cargo.toml` — Add `argon2`, `blake3`, `getrandom`, `subtle`, `uuid` (all from workspace) to `apps/cli`. **Do NOT add `argon2` to `crates/core`.**
- `apps/cli/src/http/mod.rs` *(new)* — Module declaration (`pub mod auth;`).
- `apps/cli/src/http/auth.rs` *(new)* — `AuthStore`, `AuthState`, password hashing/verification, first-run `setup_password`, session management, API token create/list/revoke/verify, `DSOT_HTTP_PASSWORD` bootstrap, and bind-safety validator.
- `apps/cli/src/commands/http.rs` *(new)* — `dsot http set-password` and `dsot http token {create, list, revoke}`.
- `apps/cli/src/commands/mod.rs` & `apps/cli/src/main.rs` — Wire `Command::Http(http::HttpCommand)`.

### Explicit Non-Goals

- **NEVER** store passwords, password hashes, API tokens, or session tokens in `dsot.db` (SQLite) or `sync_cells`.
- Do **not** build the `axum` router or middleware yet (Task 004).

---

## Detailed Requirements

### 1. Local Auth File (`<data_dir>/http_auth.json`)

```rust
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AuthFile {
    pub version: u32, // = 1
    pub password_hash: Option<String>, // Argon2id PHC string
    pub api_tokens: Vec<StoredApiToken>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredApiToken {
    pub id: Uuid,
    pub name: String,
    pub hash: String, // lowercase hex BLAKE3(raw_token)
    pub created_at_ms: i64,
    pub last_used_ms: Option<i64>,
}
```

- Stored at `<data_dir>/http_auth.json`.
- Written atomically (temp file in `<data_dir>`, mode `0600` on Unix, `sync_all`, `rename`).
- `AuthState` wraps `RwLock<AuthFile>` + `RwLock<HashMap<[u8; 32], Session>>` (in-memory only; sessions are cleared on restart).

### 2. First-Run Setup Mode & Password Operations

- `is_setup_required(&self) -> bool`: returns `true` when `password_hash.is_none() && api_tokens.is_empty()`.
- `MIN_PASSWORD_LEN = 8`.
- `setup_password(&self, password: &str) -> Result<String>`:
  - Fails with a distinct `AlreadyConfigured` error if `!is_setup_required()`.
  - Fails with `WeakPassword` if `password.len() < MIN_PASSWORD_LEN`.
  - Hashes with Argon2id (random 16-byte salt via `getrandom`), persists `http_auth.json`, and returns a newly minted session token!
- `set_password(&self, password: &str) -> Result<()>`:
  - Used by `dsot http set-password` and `DSOT_HTTP_PASSWORD` bootstrap; overwrites `password_hash` and invalidates all active in-memory sessions.
- `verify_password(&self, password: &str) -> bool`: Argon2id PHC verification.
- `bootstrap_from_env(&self)`: if `DSOT_HTTP_PASSWORD` is set and non-empty, applies it on startup (only if `password_hash` is `None`, or always—document clearly; applying when `password_hash.is_none()` avoids clobbering a password changed later, while logging if skipped).

### 3. Sessions & API Tokens

- **Sessions:** 32 random bytes (`getrandom`) encoded as lowercase hex; map key is `blake3::hash(token.as_bytes())`. Default sliding TTL: 7 days (`604_800` seconds). Provide `create_session()`, `verify_session(raw_token) -> bool`, `revoke_session(raw_token)`.
- **API Tokens:** Format `dsot_tok_<64 hex chars>` (32 random bytes). Store only `blake3::hash(raw.as_bytes()).to_hex()`. Return raw token **once** on creation. `verify_bearer(raw_token) -> bool` uses constant-time comparison (`subtle::ConstantTimeEq`) on the 32-byte digest.
- Provide `create_token(name) -> Result<(StoredApiToken, String)>`, `list_tokens() -> Vec<ApiTokenSummary>` (never includes hash!), and `revoke_token(id_or_name) -> Result<bool>`.

### 4. Bind-Safety Rule

```rust
pub fn validate_bind_policy(
    bind: SocketAddr,
    auth_required: bool,
    allow_insecure_no_auth: bool,
) -> Result<()>
```

- If `!bind.ip().is_loopback() && !auth_required && !allow_insecure_no_auth`: return an error instructing the user to keep `http.auth_required = true` or pass `--allow-insecure-no-auth`.
- Note: Binding `0.0.0.0` with `auth_required = true` and `is_setup_required() == true` IS allowed (enters Setup Mode with all data endpoints locked behind `401`).

### 5. CLI Commands (`dsot http`)

- `dsot http set-password [--stdin]` — Reads password from stdin (when `--stdin` or non-TTY) or prompts securely (or reads line with confirmation), validates min length, updates `<data_dir>/http_auth.json`.
- `dsot http token create <NAME>` — Prints raw token once (and JSON `{ "id", "name", "token" }` with `--json`).
- `dsot http token list` — Lists `id`, `name`, `created_at_ms`, `last_used_ms` (never hashes).
- `dsot http token revoke <ID_OR_NAME>` — Removes matching token.

---

## Acceptance Criteria

- [ ] `<data_dir>/http_auth.json` is created with mode `0600` on Unix and never touches `dsot.db`.
- [ ] `setup_password` succeeds once when unconfigured, rejects `< 8` chars, and returns `AlreadyConfigured` on a second call.
- [ ] Argon2id verification accepts the right password and rejects wrong passwords.
- [ ] Session creation/verification/revocation and Bearer token creation/verification/revocation all pass unit tests.
- [ ] `validate_bind_policy` refuses `0.0.0.0:8080` with `auth_required = false` unless `allow_insecure_no_auth = true`, and allows loopback `127.0.0.1:8080` with `auth_required = false`.
- [ ] `dsot http set-password --stdin`, `token create`, `token list`, and `token revoke` work cleanly in CLI tests.

---

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```
