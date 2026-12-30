# Milestone 10 (`m10`) — Task Index & Implementation Log

- **Parent Plan:** [Plan 010: Milestone 10 — In-App GitHub Issue Reporting (Web, Desktop & Android)](../../plans/010-milestone-10-github-issue-reporting.md)
- **Relevant ADRs:**
  - [ADR 002: Layered, Resilient Device Configuration](../../../docs/adr/002-configuration.md)
  - [ADR 007: Multi-Binary Architecture, HTTP REST API, and Auth](../../../docs/adr/007-multi-binary-architecture-http-api-and-auth.md)

---

## Instructions for Implementors

Before writing code for any task in `work/tasks/m10/`:

1. **Read context first:** Review [README.md](../../../README.md), [AGENTS.md](../../../AGENTS.md), [Plan 010](../../plans/010-milestone-10-github-issue-reporting.md), and your specific task file.
2. **Check the Spec Changes & Deviations Log below** *before* starting.
3. **Respect invariants & guardrails:**
   - Keep `github.token` wrapped in `config::Secret` (redacted as `***`, never synced, ignored when `***` / `[REDACTED]` in `ConfigPatch`).
   - Lean V1 scope: **no screenshot uploads or git branch commits**—only `POST /repos/{owner}/{repo}/issues` (`Issues: Read and write` PAT scope).
   - Keep all issue-creation logic inside `crates/core/src/github/` + `dsot_core::app::App`; HTTP, Tauri, and UniFFI layers must be thin translators only.
   - Offline tests only (use local `tokio::net::TcpListener` mock GitHub servers in Rust tests; fakes in Web/Android tests).
   - Respect Rust code hygiene limits (≤ 300 prod / ≤ 500 total lines per `.rs` file in `src/`, ≤ 80 lines/fn, cognitive complexity ≤ 15, ≤ 6 args, zero `unwrap`/`expect`/`panic` in prod).
4. **Verify before finishing:**
   ```bash
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   npm --prefix apps/web run check && npm --prefix apps/web run test && npm --prefix apps/web run build
   cargo clippy --locked --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings
   cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
   (cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug)
   ```
5. **Update this index when done:**
   - Mark your task's status in the table below (`[ ]` → `[x]`).
   - Log any intentional deviation in the **Spec Changes & Deviations Log** below.
   - Do **not** commit or push unless the user explicitly asks you to.

---

## Task Checklist & Dependency Order

> Tasks **003** and **004** can run in parallel once **002** is complete!

| Done | Task | Summary | Depends On |
| :---: | --- | --- | --- |
| [x] | [001-github-config-and-core-issue-service.md](./001-github-config-and-core-issue-service.md) | `[github]` config section, `ConfigEditor` support, `crates/core/src/github/` client + redacted log tail, `App::{github_status, create_github_issue}`, offline mock tests | — |
| [x] | [002-http-desktop-and-ffi-bindings.md](./002-http-desktop-and-ffi-bindings.md) | `/api/v1/github/{status, issues}` in `apps/cli`, Tauri Desktop commands in `apps/desktop/src-tauri`, and UniFFI facade in `crates/ffi` + tests | 001 |
| [x] | [003-web-and-desktop-report-ui.md](./003-web-and-desktop-report-ui.md) | `DsotClient` methods, `ReportIssueModal.svelte`, sidebar Report button, GitHub settings section in `apps/web`, and Vitest tests | 002 |
| [x] | [004-android-report-ui-and-docs.md](./004-android-report-ui-and-docs.md) | Native Android `ReportIssueDialog` + ViewModel, GitHub settings section + `ConfigPatchBuilder`, unit tests, and `docs/reference/` updates | 002 |

---

## Spec Changes & Deviations Log

Record every intentional deviation from the plan or task specification here so reviewers and downstream implementors stay aligned.

### Entry Template

```markdown
### Task NNN — <Short summary of change>
- **Spec said:** <What the task or plan originally specified>
- **Implemented instead:** <What was actually implemented>
- **Why:** <Concrete technical reason, crate constraint, or edge case discovered>
- **Impact on downstream tasks:** <None, or list affected task numbers and what they should do>
```

### Task 001 — More is hidden in logs than specified
- **Spec said:** Hide known token patterns in the attached log lines.
- **Implemented instead:** Also hides every secret of the configuration (GitHub, Discogs, S3 keys) wherever it appears, and passwords in URLs. A first line that is only half within the 32 KiB is left out.
- **Why:** S3 keys and Discogs tokens have no recognizable pattern, and half a token would not be recognized.
- **Impact on downstream tasks:** The forms say that names of files, folders, and devices are not removed.

### Task 001 — Redirects are errors, and nothing is sent twice
- **Spec said:** Nothing about redirects and retries.
- **Implemented instead:** A redirect is explained as a repository that was moved. Requests are never repeated.
- **Why:** Following a `301` turns a `POST` into a `GET`, and a repeated request could create the issue twice.
- **Impact on downstream tasks:** None.

### Task 001 — Problems of GitHub are `502`
- **Spec said:** Map `401`/`403`/`404`/`422` of GitHub to clear errors.
- **Implemented instead:** All are `DsotError::GitHub` with `ErrorKind::Upstream` (`502`), and the message says what to change.
- **Why:** A `401` from DSOT itself would log the web interface out.
- **Impact on downstream tasks:** None.

### Task 003 — Links open in the browser on desktop
- **Spec said:** Links with `target="_blank"`.
- **Implemented instead:** Also `apps/desktop/src-tauri/src/links.rs`, which opens web pages in the browser of the system. The main window is created in `lib.rs` (`"create": false` in `tauri.conf.json`), and the `open` crate is a new dependency of the desktop app only.
- **Why:** The windows of Tauri ignore such links without a handler.
- **Impact on downstream tasks:** Every other link with `target="_blank"` works on desktop as well.

### Task 003 — The dialog asks before it discards a report
- **Spec said:** A modal like the others.
- **Implemented instead:** Closing it with text in it asks first, and `Modal.svelte` stays open if its owner does not close it. The tab of the settings is part of the address (`/settings?tab=GitHub`).
- **Why:** Browsers close a dialog on the second Escape, which would lose the text.
- **Impact on downstream tasks:** On Android, a report that was not sent is kept until the app is closed.

### Task 004 — The form is tested without its dialog
- **Spec said:** `ReportIssueViewModelTest`.
- **Implemented instead:** Also `ReportFormTest`, which shows the form outside of the dialog, and a test for a missing token in `DsotAppScaffoldTest`.
- **Why:** Robolectric never finishes the layout of any text field in an `AlertDialog`. The dialog itself was tried in an emulator.
- **Impact on downstream tasks:** None.
