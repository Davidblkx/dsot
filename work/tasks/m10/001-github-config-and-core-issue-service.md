# Task 001: `[github]` Configuration & Core Issue Reporting Service (`crates/core`)

- **Milestone Index:** [work/tasks/m10/index.md](./index.md)
- **Parent Plan:** [Plan 010: Milestone 10](../../plans/010-milestone-10-github-issue-reporting.md)

---

## Objective

Add the device-local `[github]` configuration section (with `ConfigEditor` support) and implement the core GitHub issue creation service in `crates/core/src/github/` + `dsot_core::app::App::{github_status, create_github_issue}`, including optional redacted log-tail attachment and offline mock-server tests.

---

## Files & Modules in Scope

- `crates/core/src/config/github.rs` *(new)* — `GitHubConfig`, `parse_github_repo`, defaults (`repo = "Davidblkx/dsot"`), and per-field resilient extractor.
- `crates/core/src/config/{mod,extract,env,loader,template}.rs` — Wire `pub github: GitHubConfig`, `DSOT_GITHUB_*` env overrides (`DSOT_GITHUB_TOKEN`, `DSOT_GITHUB_REPO`, `DSOT_GITHUB_DEFAULT_LABELS`, `DSOT_GITHUB_BASE_URL`), and commented `[github]` block in `DEFAULT_CONFIG_TEMPLATE`.
- `crates/core/src/config/edit/` (or `edit.rs`) — Add `GitHubPatch` (`token`, `repo`, `default_labels`, `base_url`) preserving comments and ignoring `***` / `[REDACTED]` secret placeholders.
- `crates/core/src/github/mod.rs` *(new; split into `body.rs` if approaching 300 prod lines)* — `GitHubIssueKind`, `IssueContext`, `CreateGitHubIssueRequest`, `CreatedGitHubIssue`, `GitHubStatus`, Markdown body builder, redacted log tail reader, and `reqwest` client posting to `POST /repos/{owner}/{repo}/issues`.
- `crates/core/src/app/github.rs` *(new)* & `crates/core/src/app/mod.rs` & `crates/core/src/app/config.rs` — Expose `App::github_status(&self) -> GitHubStatus` and `App::create_github_issue(&self, req) -> Result<CreatedGitHubIssue>` (note: changing `[github]` settings takes effect immediately without requiring a restart!).
- `crates/core/src/lib.rs` — Export `pub mod github;`.
- `crates/core/tests/github_issues.rs` *(new)* — Offline mock-server integration tests.

### Explicit Non-Goals

- Do **not** implement screenshot uploads, base64 images, or GitHub Contents API branch commits (Lean V1).
- Do **not** wire HTTP routes, Tauri commands, or UniFFI bindings yet (Task 002).

---

## Detailed Requirements

### 1. `[github]` Config (`crates/core/src/config/github.rs`)

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GitHubConfig {
    pub token: Option<Secret>,
    pub repo: String,
    pub default_labels: Vec<String>,
    pub base_url: Option<String>,
}
```

- Default `repo`: `"Davidblkx/dsot"`.
- `parse_github_repo(&str) -> Option<(String, String)>`: accepts `"owner/repo"` or `"https://github.com/owner/repo[.git]"` (rejecting `..`, empty parts, invalid chars). Invalid `github.repo` emits `ConfigWarning::InvalidValue` and falls back to `"Davidblkx/dsot"`.
- `github.base_url`: validated as `http(s)` URL; defaults to `None` (meaning `https://api.github.com`).

### 2. Core Issue Service (`crates/core/src/github/mod.rs`)

- Validation:
  - Require non-empty `github.token` (otherwise return clear `DsotError::InvalidInput` / unconfigured error).
  - Require non-empty `title` (trimmed, ≤ 256 chars) and `description` (≤ 50,000 chars).
- Labels: merge `kind` (`Bug` → `"bug"`, `Enhancement` → `"enhancement"`, `None` → nothing) with `config.github.default_labels` (deduplicated, preserving order).
- Context & Optional Log Tail:
  - Render description + `### Context` Markdown table (`DSOT version`, `Platform`, `Screen`, optional `Viewport`, optional `Client`).
  - When `req.attach_logs` is `true` and `config.log.file` exists: read up to the last 200 lines / 32 KiB, redact secret-like tokens (`dsot_tok_[0-9a-fA-F]+`, `Bearer\s+\S+`, `token=\S+`, `github_pat_\S+`, `ghp_\S+`), and append inside `<details><summary>Recent logs</summary>\n\n```text\n...\n```\n\n</details>`.
  - Cap total body safely under 60,000 chars (GitHub's limit is 65,536).
- HTTP Call:
  - `POST {base_url}/repos/{owner}/{repo}/issues` with `Authorization: Bearer <token>`, `Accept: application/vnd.github+json`, `X-GitHub-Api-Version: 2022-11-28`, `User-Agent: dsot/<version>`, 30s timeout.
  - Map `401`/`403` (bad token or missing `Issues: Read and write` permission), `404` (repo not found or token lacks access), and `422` (validation error) into clear, human-readable `DsotError` messages.

---

## Acceptance Criteria

- [x] `DsotConfig.github` loads defaults, TOML values, and `DSOT_GITHUB_*` env overrides cleanly; `DEFAULT_CONFIG_TEMPLATE` loads with zero warnings; `github.token` is redacted in `Debug` and JSON serialization.
- [x] `ConfigEditor` patches `[github]` preserving comments and ignoring `***` / `[REDACTED]` placeholders.
- [x] `App::patch_config` updates `[github]` immediately with `restart_required = false`.
- [x] Offline mock-server tests verify issue creation, label merging, log tail + secret redaction, body length capping, unconfigured error, and GitHub `401`/`403`/`404`/`422` error handling.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace` pass cleanly.

---

## Verification

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
