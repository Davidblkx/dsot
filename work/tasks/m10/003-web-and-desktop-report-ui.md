# Task 003: Web & Desktop "Report an Issue" Modal & GitHub Settings (`apps/web`)

- **Milestone Index:** [work/tasks/m10/index.md](./index.md)
- **Parent Plan:** [Plan 010: Milestone 10](../../plans/010-milestone-10-github-issue-reporting.md)
- **Depends On:** [Task 002](./002-http-desktop-and-ffi-bindings.md)

---

## Objective

Add the **"Report" button** and **`ReportIssueModal.svelte`** plus the **GitHub settings section** to `apps/web` (automatically powering both the Web UI and the Tauri Desktop app), backed by `DsotClient` (`HttpDsotClient` + `TauriDsotClient`).

---

## Files & Modules in Scope

- `apps/web/src/lib/client/{types,index,http,tauri}.ts` — Add `GitHubStatus`, `GitHubIssueKind`, `CreateGitHubIssueRequest`, `CreatedGitHubIssue`, `githubStatus()`, and `createGitHubIssue(req)`.
- `apps/web/src/lib/config/patch.ts` — Add `github` (`repo`, `token`, `default_labels`) diff generation, ensuring untouched/redacted (`***`) tokens are NEVER sent in `ConfigPatch`.
- `apps/web/src/components/ReportIssueModal.svelte` *(new)* — Full V1 report modal (unconfigured PAT instructions → Settings shortcut, Title/Kind/Description/optional "Attach recent logs"/Context preview form, dirty-draft close confirmation, and Created state with clickable GitHub link).
- `apps/web/src/components/settings/GitHub.svelte` *(new)* & `apps/web/src/routes/SettingsView.svelte` — GitHub settings panel (`repo`, `token` via `SecretField`, `default_labels`, plus concise PAT permission hint: **Issues: Read and write**).
- `apps/web/src/components/AppShell.svelte` — Add "Report" button in the sidebar footer (and accessible on mobile web) opening `ReportIssueModal`.
- `apps/web/tests/report.test.ts` *(new)* & `apps/web/tests/patch.test.ts` & `apps/web/tests/fakes.ts` — Vitest tests for report modal flows and GitHub config patch redaction.

### Explicit Non-Goals

- Do **not** add screenshot capture, image drop zones, or clipboard image paste (Lean V1).
- Do **not** call `fetch` or `invoke` directly inside Svelte components—always go through `DsotClient`.

---

## Detailed Requirements

1. **`ReportIssueModal.svelte`:**
   - **Unconfigured (`!status.configured`):** Explains that reports create GitHub issues using a fine-grained PAT with **Issues: Read and write** on `status.repo`, with an **Open GitHub settings** button that closes the modal and navigates to `/settings`.
   - **Configured:**
     - **Title** (required, max 256 chars, autofocused)
     - **Kind** segmented radio group: `None`, `Bug`, `Feature request`
     - **Description** Markdown textarea (max 50,000 chars)
     - **Attach recent logs** checkbox (shown when `status.log_file_available` is true, with helper note that tokens are redacted)
     - **Context preview box:** shows `Repository`, `Screen` (current route), and note that DSOT version, window size, and browser/app info are included (and that public repos make reports public)
     - **Dirty close guard:** asks confirmation before closing on Escape/backdrop/Cancel when title or description is non-empty
   - **Created:** shows `Issue #<number> was created`, clickable link (`target="_blank" rel="noopener noreferrer"`), **Report another**, and **Close**.
2. **Client Context:**
   - Automatically sends `platform: capabilities.mode` (`"web"` or `"desktop"`), `screen` (current router path), `viewport: "${window.innerWidth}x${window.innerHeight}"`, and `client_info: navigator.userAgent`.

---

## Acceptance Criteria

- [x] `ReportIssueModal` works cleanly in both Web (`HttpDsotClient`) and Desktop (`TauriDsotClient`) modes.
- [x] Vitest tests cover: unconfigured prompt → Settings navigation, submitting an issue with context & `attach_logs`, error display, created link + "Report another", and `patch.ts` GitHub secret redaction.
- [x] `npm --prefix apps/web run check`, `npm --prefix apps/web run test`, `npm --prefix apps/web run build`, and `cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml` all pass cleanly.

---

## Verification

```bash
npm --prefix apps/web run check
npm --prefix apps/web run test
npm --prefix apps/web run build
cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
```
