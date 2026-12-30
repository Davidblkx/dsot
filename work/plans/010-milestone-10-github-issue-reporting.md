# Plan 010: Milestone 10 — In-App GitHub Issue Reporting (Web, Desktop & Android)

- **Status:** Approved
- **Tasks:** [work/tasks/m10/index.md](../tasks/m10/index.md)
- **References:**
  - [ADR 002: Layered, Resilient Device Configuration](../../docs/adr/002-configuration.md)
  - [ADR 007: Multi-Binary Architecture, HTTP REST API, and Auth](../../docs/adr/007-multi-binary-architecture-http-api-and-auth.md)
  - Inspired by `../caviar`'s "Report an issue" workflow, scoped to a lean V1 without screenshot branch uploads.

## Goal

Add a **"Report an issue"** button across **Web**, **Desktop (Tauri)**, and **Android** that creates a GitHub issue directly in the configured repository (default `Davidblkx/dsot`) with title, kind (`Bug`, `Feature request`, `None`), Markdown description, automatic environment/screen context, and an optional redacted recent-log attachment—backed by one shared implementation in `dsot_core::app::App`.

### Definition of Done

1. **Configuration (`[github]` in `config.toml`, device-local, never synced):**
   - `github.token: Option<Secret>` (`DSOT_GITHUB_TOKEN`, redacted as `***`, never overwritten by `***` / `[REDACTED]` in `ConfigPatch`).
   - `github.repo: String` (default `"Davidblkx/dsot"`, accepts `owner/repo` or `https://github.com/owner/repo[.git]`).
   - `github.default_labels: Vec<String>` (default `[]`, `DSOT_GITHUB_DEFAULT_LABELS`).
   - `github.base_url: Option<String>` (default `None` → `https://api.github.com`; supports offline mock-server testing & GitHub Enterprise via `DSOT_GITHUB_BASE_URL`).
   - Supported by `ConfigEditor` (`ConfigPatch`) and `DEFAULT_CONFIG_TEMPLATE`.
2. **Core GitHub Issue Service (`crates/core/src/github/` + `dsot_core::app::App`):**
   - `App::github_status() -> GitHubStatus` (`configured: bool`, `repo: String`, `log_file_available: bool`).
   - `App::create_github_issue(request: CreateGitHubIssueRequest) -> Result<CreatedGitHubIssue>` (`number: u64`, `html_url: String`).
   - Validates title (non-empty, ≤ 256 chars), description (≤ 50,000 chars), and `owner/repo`; formats clean Markdown body with environment/screen metadata; optionally tails `log.file` (last 200 lines / ≤ 32 KiB, redacting bearer/token patterns) in a collapsible `<details>` block; posts to `POST /repos/{owner}/{repo}/issues` with a 30s timeout and clear error mapping (`401`/`403`/`404`/`422`).
3. **Transports (HTTP, Tauri Desktop, UniFFI):**
   - **HTTP API (`apps/cli/src/http/`):** `GET /api/v1/github/status` and `POST /api/v1/github/issues` (behind existing auth middleware).
   - **Desktop (`apps/desktop/src-tauri/`):** `github_status` and `create_github_issue` Tauri commands delegating to `App`.
   - **FFI (`crates/ffi/`):** `github_status()` and `create_github_issue(...)` on `DsotApp` with UniFFI DTOs.
4. **UI Across All 3 Apps:**
   - **Web & Desktop (`apps/web`):** Sidebar "Report" button opening `ReportIssueModal` (unconfigured PAT setup prompt linking to **Settings → GitHub**, form with Title / Kind / Description / optional "Attach recent logs" / auto-context preview, dirty-draft close confirmation, and success view with clickable GitHub issue link), plus a **GitHub** section in `SettingsView`.
   - **Android (`apps/android`):** "Report an issue" action in Settings (and top app bar/overflow menu) opening a Material 3 Report dialog/screen with the exact same flow (including Android version/device model/screen context and optional log tail from `<filesDir>/logs/dsot.log`), plus a **GitHub** section in `SettingsScreen`.
5. **Docs Updated:** Document `[github]` in `docs/reference/configuration.md` and `/api/v1/github/*` in `docs/reference/http-api.md`.

### Explicit Non-Goals (Lean V1)

- Screenshot capture, clipboard image paste, or committing image attachments to a `issue-attachments` git branch (only `Issues: Read and write` PAT permission is needed in V1!).
- Arbitrary file attachments.
- CLI `dsot report` subcommand.

---

## Phase 1: `[github]` Configuration & Core Issue Service (`crates/core`)

**Modules:** `crates/core/src/config/github.rs` *(new)*, `crates/core/src/config/{mod,extract,env,loader,template,edit}.rs`, `crates/core/src/github/mod.rs` *(new)*, `crates/core/src/app/github.rs` *(new)*

- **`GitHubConfig`:**
  - `token: Option<Secret>`
  - `repo: String` (default `"Davidblkx/dsot"`, validated via `parse_github_repo` accepting `owner/repo` or `https://github.com/owner/repo`)
  - `default_labels: Vec<String>` (default `[]`)
  - `base_url: Option<String>` (validated as `http(s)` URL)
- **Issue Service (`crates/core/src/github/mod.rs`):**
  - `GitHubIssueKind` enum: `None`, `Bug` (`"bug"` label), `Enhancement` (`"enhancement"` label).
  - `IssueContext`: `platform: String` (`"web"`, `"desktop"`, `"android"`), `screen: String`, `viewport: Option<String>`, `client_info: Option<String>` (browser user-agent or Android device/SDK).
  - `CreateGitHubIssueRequest`: `title`, `description`, `kind`, `context`, `attach_logs: bool`.
  - **Markdown Body Builder:**
    - User description (or `_No description provided._`)
    - `### Context` table: DSOT core version, platform, screen, viewport/client info
    - Optional `<details><summary>Recent logs</summary>\n\n```text\n...\n```\n\n</details>` when `attach_logs == true` and `config.log.file` exists (reads up to last 200 lines / 32 KiB, redacting `dsot_tok_[0-9a-f]+`, `Bearer \S+`, `token=\S+`, `github_pat_\S+`, `ghp_\S+`).
    - Stays safely under GitHub's 65,536-character body limit.
  - **HTTP Request:** `POST {base_url}/repos/{owner}/{repo}/issues` with `Authorization: Bearer <token>`, `Accept: application/vnd.github+json`, `X-GitHub-Api-Version: 2022-11-28`, `User-Agent: dsot/<version>`, 30s timeout.
  - **Offline Tests:** Local `tokio::net::TcpListener` mock GitHub server testing happy path, label merging, log tail + secret redaction, body length capping, missing token (`400`/config error), and GitHub `401`/`403`/`404`/`422` error mapping.

---

## Phase 2: HTTP API, Tauri Desktop Commands & UniFFI Facade

**Modules:** `apps/cli/src/http/github.rs` *(new)*, `apps/cli/src/http/mod.rs`, `apps/desktop/src-tauri/src/commands/github.rs` *(new)*, `apps/desktop/src-tauri/src/lib.rs`, `crates/ffi/src/`

- **HTTP API (`apps/cli`):**
  - `GET /api/v1/github/status` → `{ "configured": bool, "repo": "Davidblkx/dsot", "log_file_available": bool }`
  - `POST /api/v1/github/issues` → `201 Created { "number": 42, "html_url": "https://github.com/..." }`
  - Add router tests with mock GitHub server.
- **Desktop (`apps/desktop/src-tauri`):**
  - `#[tauri::command] github_status` and `#[tauri::command] create_github_issue` wired into `handler()` (and automatically checked by `the_interface_and_the_app_have_the_same_commands`!).
- **UniFFI (`crates/ffi`):**
  - Expose `FfiGitHubStatus`, `FfiGitHubIssueKind`, `FfiIssueContext`, `FfiCreateGitHubIssue`, `FfiCreatedGitHubIssue` and `DsotApp::{github_status, create_github_issue}` with offline Rust facade tests.

---

## Phase 3: Web & Desktop UI (`apps/web`)

**Modules:** `apps/web/src/lib/client/{types,index,http,tauri}.ts`, `apps/web/src/lib/config/patch.ts`, `apps/web/src/components/ReportIssueModal.svelte` *(new)*, `apps/web/src/components/settings/GitHub.svelte` *(new)*, `apps/web/src/components/AppShell.svelte`, `apps/web/src/routes/SettingsView.svelte`

- **Sidebar "Report" button (`AppShell.svelte`):** Visible in both Web and Desktop (and in mobile web menu), opens `ReportIssueModal`.
- **`ReportIssueModal.svelte`:**
  - Fetches `client.githubStatus()`.
  - **Not configured:** Explains that reports create GitHub issues using a fine-grained PAT with **Issues: Read and write** on the repo, with an **Open GitHub settings** button navigating straight to `/settings`.
  - **Configured:** Form with Title (required, autofocus), Kind segmented control (`None` / `Bug` / `Feature request`), Markdown Description textarea, **"Attach recent logs"** checkbox (shown when `log_file_available` is true, noting tokens are redacted), Context preview box (repository, current route, window size, public-repo notice), Cancel/Escape dirty-draft guard, and Submit button with loading state.
  - **Created:** Shows `Issue #<N> created` with clickable external link (`target="_blank" rel="noopener noreferrer"`), **Report another**, and **Close**.
- **Settings (`GitHub.svelte`):** Edit `github.repo`, `github.token` (using `SecretField` so untouched `***` is never submitted), and `github.default_labels`.
- **Vitest Tests:** Unconfigured state → settings navigation, form submit with context + `attach_logs`, dirty close guard, and `patch.ts` GitHub secret redaction.

---

## Phase 4: Native Android UI (`apps/android`) & Docs Update

**Modules:** `apps/android/app/src/main/java/pt/davidpires/dsot/data/{DsotBackend,DsotRepository}.kt`, `apps/android/app/src/main/java/pt/davidpires/dsot/ui/report/` *(new)*, `apps/android/app/src/main/java/pt/davidpires/dsot/ui/settings/`, `apps/android/app/src/main/java/pt/davidpires/dsot/ui/DsotAppScaffold.kt`, `docs/reference/{configuration,http-api}.md`

- **Android Report Flow (`ReportIssueDialog.kt` / `ReportIssueViewModel.kt`):**
  - Accessible from top bar / Settings on both compact (cover screen) and expanded (unfolded Z Fold) layouts.
  - Same unconfigured PAT prompt → Settings shortcut, Title / Kind chips / Description / optional "Attach recent logs" toggle / Android context preview (screen, Android SDK + device model), and success card with "Open on GitHub" browser intent.
  - Unit tests in `ReportIssueViewModelTest.kt` using `FakeDsotBackend`.
- **Android Settings (`SettingsScreen.kt` & `ConfigPatchBuilder.kt`):** Add GitHub section (`repo`, `token`, `default_labels`) with secret redaction tests.
- **Docs:** Update `docs/reference/configuration.md` (`[github]` table) and `docs/reference/http-api.md` (`/api/v1/github/*`).

---

## Verification Matrix

1. **Rust Workspace (`cargo test --workspace` & `cargo clippy --workspace --all-targets -- -D warnings`):** Unit & mock-server tests for `[github]` config, `ConfigEditor`, `crates/core/src/github`, `apps/cli` HTTP routes, and `crates/ffi` facade.
2. **Web (`apps/web`):** `npm run check`, `npm run test` (new `report.test.ts` + `patch.test.ts`), and `npm run build`.
3. **Desktop (`apps/desktop/src-tauri`):** `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked` (including Web↔Tauri IPC command parity test).
4. **Android (`apps/android`):** `./gradlew :app:testDebugUnitTest :app:lintDebug` (new `ReportIssueViewModelTest` + `ConfigPatchBuilderTest`).

---

## Proposed Task Breakdown (`work/tasks/m10/` — After Plan Approval)

1. `001-github-config-and-core-issue-service.md` — `[github]` config section, `ConfigEditor` support, `crates/core/src/github/` issue client + log tail redaction, `App::{github_status, create_github_issue}`, and offline mock-server tests.
2. `002-http-desktop-and-ffi-bindings.md` — `/api/v1/github/{status, issues}` in `apps/cli`, Tauri commands in `apps/desktop/src-tauri`, and UniFFI bindings in `crates/ffi` + tests.
3. `003-web-and-desktop-report-ui.md` — `DsotClient` methods, `ReportIssueModal.svelte`, sidebar Report button, GitHub settings section in `apps/web`, and Vitest tests.
4. `004-android-report-ui-and-docs.md` — Android `ReportIssueDialog` + `ReportIssueViewModel`, Android GitHub settings section + `ConfigPatchBuilder`, unit tests, and `docs/reference/{configuration,http-api}.md` updates.
