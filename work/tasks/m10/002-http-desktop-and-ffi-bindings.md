# Task 002: HTTP API, Tauri Desktop Commands & UniFFI Bindings

- **Milestone Index:** [work/tasks/m10/index.md](./index.md)
- **Parent Plan:** [Plan 010: Milestone 10](../../plans/010-milestone-10-github-issue-reporting.md)
- **Depends On:** [Task 001](./001-github-config-and-core-issue-service.md)

---

## Objective

Expose `App::github_status` and `App::create_github_issue` through all three thin transport layers: **HTTP API (`apps/cli`)**, **Tauri Desktop (`apps/desktop/src-tauri`)**, and **UniFFI (`crates/ffi`)**, with automated tests for each.

---

## Files & Modules in Scope

- `apps/cli/src/http/github.rs` *(new)* & `apps/cli/src/http/mod.rs` — Mount `GET /api/v1/github/status` and `POST /api/v1/github/issues` on the authenticated (`private`) router.
- `apps/cli/src/http/tests/` — Add offline HTTP router test exercising `/api/v1/github/status` (unconfigured & configured) and `POST /api/v1/github/issues` (returns `201 Created`) against a local mock GitHub server.
- `apps/desktop/src-tauri/src/commands/github.rs` *(new)*, `apps/desktop/src-tauri/src/commands/mod.rs`, `apps/desktop/src-tauri/src/lib.rs` — Add `#[tauri::command] github_status` and `#[tauri::command] create_github_issue` registered in `handler()`.
- `crates/ffi/src/` — Add UniFFI DTOs (`FfiGitHubStatus`, `FfiGitHubIssueKind`, `FfiIssueContext`, `FfiCreateGitHubIssue`, `FfiCreatedGitHubIssue`) and `DsotApp::{github_status, create_github_issue}` + offline test in `crates/ffi/tests/ffi_facade.rs`.

### Explicit Non-Goals

- Do **not** build Svelte or Android UI screens yet (Tasks 003 and 004).
- Do **not** duplicate validation or Markdown formatting in HTTP, Tauri, or FFI handlers—delegate directly to `dsot_core::app::App`.

---

## Detailed Requirements

1. **HTTP API (`apps/cli/src/http/github.rs`):**
   - `GET /api/v1/github/status` → `200 OK` `{ "configured": bool, "repo": "...", "log_file_available": bool }`
   - `POST /api/v1/github/issues` → `201 Created` `{ "number": 42, "html_url": "..." }`
   - Both routes live behind `guard::require_login` (never public!).
2. **Tauri Desktop (`apps/desktop/src-tauri/src/commands/github.rs`):**
   - `github_status(state: State<'_, DesktopState>) -> CmdResult<GitHubStatus>`
   - `create_github_issue(state: State<'_, DesktopState>, request: CreateGitHubIssueRequest) -> CmdResult<CreatedGitHubIssue>`
   - Note: `apps/desktop/src-tauri/tests/commands.rs` checks that `apps/web/src/lib/client/tauri.ts` and `lib.rs` have matching command names—either add the two stub methods in `tauri.ts` in Task 003 or coordinate cleanly so `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml` stays green! (If needed, update `tauri.ts` + `index.ts` + `http.ts` minimal client methods or adjust in Task 003—keep all tests passing at the end of Task 002!)
3. **UniFFI (`crates/ffi/src/`):**
   - Keep every file ≤ 300 prod lines (`code_hygiene.rs` checks `crates/ffi/src/`).
   - Expose `github_status(&self) -> Result<FfiGitHubStatus, FfiError>` and `create_github_issue(&self, request: FfiCreateGitHubIssue) -> Result<FfiCreatedGitHubIssue, FfiError>`.

---

## Acceptance Criteria

- [x] `GET /api/v1/github/status` and `POST /api/v1/github/issues` require auth (`401` when logged out) and pass offline mock-server tests.
- [x] `apps/desktop/src-tauri` passes `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked`.
- [x] `crates/ffi` passes `cargo test --workspace` (including a new FFI test calling `github_status` and `create_github_issue`) and `cargo clippy --workspace --all-targets -- -D warnings`.

---

## Verification

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo clippy --locked --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
```
