# Task 004: Android "Report an Issue" UI, Settings & Reference Docs

- **Milestone Index:** [work/tasks/m10/index.md](./index.md)
- **Parent Plan:** [Plan 010: Milestone 10](../../plans/010-milestone-10-github-issue-reporting.md)
- **Depends On:** [Task 002](./002-http-desktop-and-ffi-bindings.md)

---

## Objective

Add native **"Report an issue"** UI and **GitHub settings** to `apps/android` (Kotlin + Jetpack Compose, working cleanly on both phone/cover screen and unfolded Z Fold layouts), with unit tests against `FakeDsotBackend`, and update `docs/reference/configuration.md` and `docs/reference/http-api.md`.

---

## Files & Modules in Scope

- `apps/android/app/src/main/java/pt/davidpires/dsot/data/{DsotBackend,DsotRepository,Config}.kt` — Wire `githubStatus()`, `createGitHubIssue(...)`, and `GitHubConfig` DTOs from UniFFI bindings.
- `apps/android/app/src/main/java/pt/davidpires/dsot/ui/report/ReportIssueViewModel.kt` & `ReportIssueDialog.kt` *(new)* — Native Material 3 report flow (unconfigured PAT setup prompt → Settings shortcut, Title / Kind `FilterChip`s / Description / optional "Attach recent logs" switch / Android context preview, and Created state with `ACTION_VIEW` intent to open the GitHub issue in the browser).
- `apps/android/app/src/main/java/pt/davidpires/dsot/ui/DsotAppScaffold.kt` — Add "Report an issue" action in the app chrome/top bar or Settings entry so it is easy to reach from any screen while preserving the current screen name for context!
- `apps/android/app/src/main/java/pt/davidpires/dsot/ui/settings/{SettingsScreen,SettingsSections,SettingsViewModel,ConfigPatchBuilder}.kt` — Add GitHub settings section (`repo`, `token` masked/never clobbering `***`, `default_labels`).
- `apps/android/app/src/test/java/pt/davidpires/dsot/` — Update `FakeDsotBackend.kt`, add `ui/ReportIssueViewModelTest.kt`, and extend `ui/settings/ConfigPatchBuilderTest.kt`.
- `docs/reference/configuration.md` & `docs/reference/http-api.md` — Document `[github]` config keys + `DSOT_GITHUB_*` env vars and `/api/v1/github/{status, issues}` endpoints.

### Explicit Non-Goals

- Do **not** add screenshot capture or gallery image picker (Lean V1).
- Do **not** add new Android permissions.

---

## Detailed Requirements

1. **Android Context Metadata:**
   - Pass `platform = "android"`, `screen` (current navigation destination name), `viewport` (optional DP dimensions or screen class), and `client_info = "Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT}), ${Build.MANUFACTURER} ${Build.MODEL}"`.
2. **Optional Log Attachment:**
   - Shown when `status.logFileAvailable` is `true` (backed by `<filesDir>/logs/dsot.log` via `config.log.file`).
3. **Secret Safety in `ConfigPatchBuilder.kt`:**
   - Untouched or redacted (`***`) `github.token` must be omitted from the generated JSON patch so existing tokens are never overwritten.
4. **Docs Consistency:**
   - Keep `docs/reference/configuration.md` and `docs/reference/http-api.md` accurate and free of broken Markdown links.

---

## Acceptance Criteria

- [x] `ReportIssueViewModelTest` and `ConfigPatchBuilderTest` pass against `FakeDsotBackend`.
- [x] `cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug` passes cleanly with zero errors/warnings.
- [x] `docs/reference/configuration.md` and `docs/reference/http-api.md` document `[github]` and `/api/v1/github/*` accurately.
- [x] Full workspace verification (`cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`) passes cleanly.

---

## Verification

```bash
cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```
