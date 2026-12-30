# Milestone 8 (`m8`) — Task Index & Implementation Log

- **Parent Plan:** [Plan 008: Milestone 8 — GitHub CI, Signed Multi-Platform Releases, Docker GHCR, and Local Nushell Debug Builder](../../plans/008-milestone-8-ci-and-release-pipelines.md)
- **Relevant ADRs:**
  - [ADR 007: Multi-Binary Architecture, HTTP REST API, and Auth](../../../docs/adr/007-multi-binary-architecture-http-api-and-auth.md)

---

## Instructions for Implementors

Before writing code for any task in `work/tasks/m8/`:

1. **Read context first:** Review [README.md](../../../README.md), [AGENTS.md](../../../AGENTS.md), [Plan 008](../../plans/008-milestone-8-ci-and-release-pipelines.md), and your specific task file.
2. **Check the Spec Changes & Deviations Log below** *before* starting.
3. **Follow security & release hygiene rules:**
   - **Never commit keystores, certificates, or secrets.** All signing credentials come from environment variables / GitHub Secrets and decoded temporary files must be created with `umask 077` and deleted in `if: always()`.
   - **Never trigger releases from raw tag pushes alone**—use `release: types: [published]` (plus `workflow_dispatch` with `tag` input for retries), matching the governance in `docs/create-release.md`.
   - Use `cache-disabled: true` on signed Android release Gradle builds.
   - Keep `apps/android/app/build.gradle.kts` F-Droid-friendly (`dependenciesInfo { includeInApk = false; includeInBundle = false }`, `vcsInfo.include = false`).
   - Do **not** include Intel macOS (`x86_64-apple-darwin`) targets in CLI or Desktop release matrices.
4. **Verify before finishing:**
   - Rust workspace: `cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings`
   - Web: `npm --prefix apps/web run check && npm --prefix apps/web run test && npm --prefix apps/web run build`
   - Android: `cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug`
   - Workflows: validate YAML syntax (and `actionlint` if installed)
   - Nushell script: verify syntax (`nu --ide-check` / `nu scripts/build-debug.nu --help` if `nu` is installed)
5. **Update this index when done:**
   - Mark your task's status in the table below (`[ ]` → `[x]`).
   - Log any intentional deviation in the **Spec Changes & Deviations Log** below.
   - Do **not** commit or push unless the user explicitly asks you to.

---

## Task Checklist & Dependency Order

> Tasks **001**, **002**, and **004** can be started in parallel; **003** depends on **001**.

| Done | Task | Summary | Depends On |
| :---: | --- | --- | --- |
| [ ] | [001-android-and-desktop-signing-prep.md](./001-android-and-desktop-signing-prep.md) | Android `build.gradle.kts` release signing + R8 `proguard-rules.pro` + `DSOT_ANDROID_PROFILE=release` in `scripts/build-android-ffi.sh`; Desktop signing config check | — |
| [ ] | [002-github-ci-workflows.md](./002-github-ci-workflows.md) | `.github/workflows/ci.yml` (Rust, Web, Desktop) and `.github/workflows/android-ci.yml` | — |
| [ ] | [003-github-release-and-docker-workflows.md](./003-github-release-and-docker-workflows.md) | `.github/workflows/release.yml` (version check, Web zip, CLI, signed Desktop [no Intel Mac], signed Android APK) and `.github/workflows/release-docker.yml` (multi-arch GHCR) | 001 |
| [ ] | [004-nushell-debug-script-and-release-docs.md](./004-nushell-debug-script-and-release-docs.md) | `scripts/build-debug.nu` local debug builder and `docs/create-release.md` release runbook + `README.md` link | — |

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
