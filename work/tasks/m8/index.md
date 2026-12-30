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
| [x] | [001-android-and-desktop-signing-prep.md](./001-android-and-desktop-signing-prep.md) | Android `build.gradle.kts` release signing + R8 `proguard-rules.pro` + `DSOT_ANDROID_PROFILE=release` in `scripts/build-android-ffi.sh`; Desktop signing config check | — |
| [x] | [002-github-ci-workflows.md](./002-github-ci-workflows.md) | `.github/workflows/ci.yml` (Rust, Web, Desktop) and `.github/workflows/android-ci.yml` | — |
| [x] | [003-github-release-and-docker-workflows.md](./003-github-release-and-docker-workflows.md) | `.github/workflows/release.yml` (version check, Web zip, CLI, signed Desktop [no Intel Mac], signed Android APK) and `.github/workflows/release-docker.yml` (multi-arch GHCR) | 001 |
| [x] | [004-nushell-debug-script-and-release-docs.md](./004-nushell-debug-script-and-release-docs.md) | `scripts/build-debug.nu` local debug builder and `docs/create-release.md` release runbook + `README.md` link | — |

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

### Task 001 — One native build per kind of app build
- **Spec said:** Pass `DSOT_ANDROID_PROFILE=release` into `buildFfiLibs`.
- **Implemented instead:** `buildFfiLibs` (debug, or what `-Pdsot.profile` / `DSOT_ANDROID_PROFILE` says) and `buildFfiLibsRelease` (always release), with a folder each. `-Pdsot.abis` accepts commas and also sets `abiFilters`; libraries of ABIs that were built before are deleted.
- **Why:** A release APK can never contain an unoptimized library, and no ABI for which only JNA has a library, on which the app would crash.
- **Impact on downstream tasks:** None

### Task 001 — Windows signing settings
- **Spec said:** Tauri picks up `WINDOWS_CERTIFICATE` by itself.
- **Implemented instead:** `tauri.conf.json` has the digest and timestamp server; `release.yml` imports the certificate and passes its thumbprint with `--config`.
- **Why:** Tauri only does this for Apple certificates.
- **Impact on downstream tasks:** 003 has the import step.

### Task 002 — Newer versions of the actions
- **Spec said:** `checkout@v4`, `setup-node@v4`, `setup-java@v4`, `setup-gradle@v4` and so on.
- **Implemented instead:** The current versions that use Node 24, but `setup-gradle@v5`.
- **Why:** GitHub removed Node 20, which the old ones need, from its runners in September 2026. `setup-gradle@v6` caches with a proprietary component that has its own terms of use.
- **Impact on downstream tasks:** 003 does the same.

### Task 002 — `music_brainz` is formatted
- **Spec said:** `cargo fmt --all --check`.
- **Implemented instead:** The same; `cargo fmt --all` was run once, which only changed the layout of code in `crates/music_brainz`.
- **Why:** The check would have failed.
- **Impact on downstream tasks:** None

### Task 003 — Desktop builds without signing secrets
- **Spec said:** The plan left open whether to fail.
- **Implemented instead:** With none of the secrets of a platform there is a warning and an unsigned build (ad-hoc on macOS). With only some of them the build fails. Android always needs its secrets.
- **Why:** Certificates for macOS and Windows cost money, and a release should be possible before there are any.
- **Impact on downstream tasks:** 004 documents it.

### Task 003 — Runners, names and scripts
- **Spec said:** `ubuntu-latest` for Linux files; names of the installers were open.
- **Implemented instead:** `ubuntu-24.04` for released Linux programs; installers are named `dsot-desktop-vX.Y.Z-<platform>`. The version check and the upload are in `scripts/check-release-version.sh` and `scripts/upload-release-assets.sh`.
- **Why:** A newer `ubuntu-latest` would silently need a newer glibc. The scripts work on every platform and can be tried locally.
- **Impact on downstream tasks:** None

### Task 003 — Cross-compiled Docker image
- **Spec said:** QEMU for `linux/arm64`.
- **Implemented instead:** The `Dockerfile` cross-compiles, and only its last stage is emulated.
- **Why:** Compiling DSOT under emulation takes very long.
- **Impact on downstream tasks:** None

### Task 004 — `desktop --bundle`
- **Spec said:** `tauri build --debug`.
- **Implemented instead:** Without installers, unless `--bundle` is passed.
- **Why:** Making them takes longer and is not needed to try a change.
- **Impact on downstream tasks:** None

### Task 001 — Lint does not ask for ChromeOS support
- **Spec said:** Lint passes and releases have `arm64-v8a` and `armeabi-v7a`.
- **Implemented instead:** The lint check `ChromeOsAbiSupport` is turned off.
- **Why:** It demands x86_64 in every build, which contradicts the ABIs of releases.
- **Impact on downstream tasks:** None

### Task 004 — Two lines of the desktop `Cargo.toml`
- **Spec said:** Nothing.
- **Implemented instead:** `tauri` and `tauri-build` have `features = []`, which means the same.
- **Why:** `tauri build` rewrites them like that, so every build changed the working tree.
- **Impact on downstream tasks:** None

### Verification notes
- **Done locally:** `actionlint`; the signing checks of the workflow with and without values; a release APK with a test key on an emulator (Deezer search and import, every screen); the Linux installers in an Ubuntu 24.04 container; the image for both platforms; `cargo check` of the CLI and desktop app for Windows (GNU) and macOS (Apple Silicon).
- **Only possible on GitHub:** the workflows themselves, signing with real certificates, notarization, the `.dmg`, `.msi` and `.exe` installers, and publishing.
