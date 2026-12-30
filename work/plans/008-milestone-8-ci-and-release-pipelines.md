# Plan 008: Milestone 8 — GitHub CI, Signed Multi-Platform Releases, Docker GHCR, and Local Nushell Debug Builder

- **Status:** Approved
- **Tasks:** [work/tasks/m8/index.md](../tasks/m8/index.md)
- **References:**
  - [README.md](../../README.md) (North Star)
  - [ADR 007: Multi-Binary Architecture, HTTP REST API, and Auth](../../docs/adr/007-multi-binary-architecture-http-api-and-auth.md)
  - Follows the GitHub Release governance conventions from `../caviar/docs/create-release.md` (never push raw tags manually; publish releases through GitHub Releases; clean cache-disabled signed builds; F-Droid-friendly APK metadata).

## Goal

Establish automated **GitHub CI**, **signed multi-platform GitHub Releases** (CLI, Web zip, Desktop macOS Apple Silicon / Linux / Windows, Android signed APK, and multi-arch GHCR Docker image), a **release runbook (`docs/create-release.md`)**, and a **local Nushell debug build script (`scripts/build-debug.nu`)**.

### Definition of Done

1. **Continuous Integration (`.github/workflows/ci.yml` & `.github/workflows/android-ci.yml`):**
   - Runs on PRs and pushes to `main` and `next_gen`.
   - Verifies Rust (`fmt`, `clippy -D warnings`, `test --workspace`), Web (`check`, `test`, `build`), Desktop (`clippy`, `test`), and Android (`testDebugUnitTest`, `lintDebug`).
2. **Release Signing Ready (Android + Desktop):**
   - `apps/android/app/build.gradle.kts` supports `DSOT_KEYSTORE_PATH` / `DSOT_KEYSTORE_PASSWORD` / `DSOT_KEY_ALIAS` / `DSOT_KEY_PASSWORD`, R8 minification with UniFFI/JNA/rustls-platform-verifier ProGuard keep rules, `vcsInfo.include = false`, `dependenciesInfo { includeInApk = false; includeInBundle = false }`, and `scripts/build-android-ffi.sh` supports `DSOT_ANDROID_PROFILE=release`.
   - Desktop release workflow wires Apple Developer signing & notarization secrets (macOS `aarch64-apple-darwin` — no Intel Mac) and Windows Authenticode signing secrets, with clean secret checks and documentation.
3. **GitHub Release Pipelines (triggered by `release: types: [published]` + `workflow_dispatch` retry by tag):**
   - **Tag check:** Verifies `vX.Y.Z` matches `Cargo.toml`, `apps/web/package.json`, `apps/desktop/src-tauri/tauri.conf.json`, and `apps/android/app/build.gradle.kts` (`versionName`).
   - **Web UI bundle:** Uploads `dsot-web-vX.Y.Z.zip` + `dsot-web-vX.Y.Z.zip.sha256` (exact format expected by `dsot web install`).
   - **CLI (`dsot`):** Uploads archives + `.sha256` for Linux (`x86_64`, `aarch64`), macOS (`aarch64`), and Windows (`x86_64`).
   - **Desktop (Tauri v2):** Uploads Linux (`.deb`, `.AppImage`), macOS (`aarch64` `.dmg`), and Windows (`x86_64` `.msi`/`.exe`) + `.sha256`.
   - **Android:** Clean (`cache-disabled: true`) signed release build for `arm64-v8a` + `armeabi-v7a`, uploading `dsot-vX.Y.Z-android.apk` + `.sha256` (deleting decoded keystore in `if: always()`).
   - **Docker (GHCR):** Multi-arch `linux/amd64` + `linux/arm64` pushed to `ghcr.io/davidblkx/dsot` (`X.Y.Z`, `X.Y`, `sha-<short>`, and `latest` on default branch pushes).
4. **Local Nushell Debug Build Script (`scripts/build-debug.nu`):**
   - Ergonomic CLI supporting `cli`, `web`, `desktop`, `android` (with `--abis`), and `all` targets to build local debug binaries/APKs and print output paths.
5. **Release Runbook (`docs/create-release.md`):**
   - Follows `../caviar/docs/create-release.md`: never push raw tags manually, one-time keystore & desktop signing secret setup, version bump checklist (including `versionCode`), verification commands, `gh release create` / GitHub UI instructions, workflow retry commands, and AI agent rules when `gh` is unavailable.

### Explicit Non-Goals

- Intel macOS (`x86_64-apple-darwin`) builds — explicitly excluded.
- Google Play Store / Apple App Store automated upload or Tauri auto-updater server.
- VPS SSH auto-deploy (DSOT is self-hosted by users; GHCR image is the container distribution artifact).

---

## Phase 1: Android & Desktop Release Signing Preparation

**Files:** `apps/android/app/build.gradle.kts`, `apps/android/app/proguard-rules.pro` *(new)*, `scripts/build-android-ffi.sh`, `apps/desktop/src-tauri/tauri.conf.json`

- **Android signing & release build (`apps/android/app/build.gradle.kts`):**
  - Read `DSOT_KEYSTORE_PATH`, `DSOT_KEYSTORE_PASSWORD`, `DSOT_KEY_ALIAS`, `DSOT_KEY_PASSWORD` from env (when `DSOT_KEYSTORE_PATH` is set, configure `signingConfigs.create("release")`; otherwise release builds stay unsigned).
  - Configure `buildTypes.release`: `isMinifyEnabled = true`, `isShrinkResources = true`, `proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")`, `signingConfig = signingConfigs.findByName("release")`, `vcsInfo.include = false`.
  - Disable `dependenciesInfo` (`includeInApk = false`, `includeInBundle = false`) for F-Droid compatibility.
  - Add `apps/android/app/proguard-rules.pro` keeping `com.sun.jna.**`, `pt.davidpires.dsot.ffi.**`, `pt.davidpires.dsot.data.NativeSetup`, and `org.rustls.platformverifier.**` so R8 never strips JNI/UniFFI entrypoints.
  - Pass `DSOT_ANDROID_PROFILE=release` from Gradle to `scripts/build-android-ffi.sh` for release tasks (or accept `DSOT_ANDROID_PROFILE` env var, defaulting to `debug` for local debug builds and `release` for `assembleRelease` so release APKs contain optimized stripped `.so` libraries!).
- **Desktop signing readiness (`apps/desktop/src-tauri/tauri.conf.json`):**
  - Ensure `bundle.macOS` and `bundle.windows` are cleanly configured to pick up Apple (`APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`) and Windows (`WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD`) signing credentials automatically in `tauri-apps/tauri-action` when configured.

---

## Phase 2: Continuous Integration Workflows

**Files:** `.github/workflows/ci.yml` *(new)*, `.github/workflows/android-ci.yml` *(new)*

- **`.github/workflows/ci.yml`:**
  - Triggers: `push` to `[main, next_gen]`, `pull_request`. `concurrency` with `cancel-in-progress: true`, `permissions: contents: read`.
  - Job `rust`: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (with `Swatinem/rust-cache@v2`).
  - Job `web`: Node 22 + `npm ci`, `npm run check`, `npm run test`, `npm run build` in `apps/web`.
  - Job `desktop`: Linux runner with WebKitGTK dev packages (`libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`), builds `apps/web`, runs `cargo clippy --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings` and `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml`.
- **`.github/workflows/android-ci.yml`:**
  - Triggers on `apps/android/**`, `crates/ffi/**`, `crates/core/**`, `scripts/build-android-ffi.sh`, `.github/workflows/android-ci.yml`.
  - Sets up Rust + JDK 17 + `gradle/actions/setup-gradle@v4`, runs `./gradlew :app:testDebugUnitTest :app:lintDebug`, uploads reports on failure.

---

## Phase 3: Signed Release Workflows & Multi-Arch GHCR Docker

**Files:** `.github/workflows/release.yml` *(new)*, `.github/workflows/release-docker.yml` *(new)*

Following Caviar's governance: **releases are triggered on `release: types: [published]`** (never by pushing raw tags) + `workflow_dispatch` with `tag` input for retries.

- **`.github/workflows/release.yml`** (`permissions: contents: write`, `concurrency: cancel-in-progress: false`):
  1. **`verify-version` job:** Checks out `refs/tags/${TAG}`, validates `^v[0-9]+\.[0-9]+\.[0-9]+$` and confirms `Cargo.toml`, `apps/web/package.json`, `apps/desktop/src-tauri/tauri.conf.json`, and `apps/android/app/build.gradle.kts` all match `X.Y.Z`.
  2. **`web` job:** Builds `apps/web`, runs `npm run package:zip`, verifies `dsot-web-vX.Y.Z.zip` + `.sha256`, and uploads both to the GitHub Release via `gh release upload --clobber`.
  3. **`cli` job (matrix):**
     - `x86_64-unknown-linux-gnu` (`ubuntu-latest`) → `dsot-vX.Y.Z-linux-x86_64.tar.gz` + `.sha256`
     - `aarch64-unknown-linux-gnu` (`ubuntu-24.04-arm` or `cross`) → `dsot-vX.Y.Z-linux-aarch64.tar.gz` + `.sha256`
     - `aarch64-apple-darwin` (`macos-latest`) → `dsot-vX.Y.Z-macos-aarch64.tar.gz` + `.sha256`
     - `x86_64-pc-windows-msvc` (`windows-latest`) → `dsot-vX.Y.Z-windows-x86_64.zip` + `.sha256`
  4. **`desktop` job (matrix — Linux `x86_64`, macOS `aarch64`, Windows `x86_64`; no Intel Mac):**
     - Uses `tauri-apps/tauri-action@v0` (or `npx tauri build` + `gh release upload --clobber` + `.sha256` generation) with Apple signing/notarization and Windows Authenticode signing env vars wired from GitHub Secrets (fails fast if signing secrets are missing on signed targets, or clearly gated by a repo variable `DESKTOP_SIGNING_ENABLED`? — let's fail cleanly if required signing secrets are missing, matching Caviar's strictness, OR check secrets cleanly per OS!).
  5. **`android` job (`ubuntu-latest`, `cache-disabled: true` on Gradle):**
     - Installs Rust Android targets (`aarch64-linux-android`, `armv7-linux-androideabi`) + `cargo-ndk` + Android NDK.
     - Decodes `ANDROID_KEYSTORE_BASE64` with `umask 077` into `$RUNNER_TEMP/dsot-release.jks` (fails clearly with pointer to `docs/create-release.md` if any secret is missing).
     - Builds `DSOT_ANDROID_PROFILE=release ./gradlew assembleRelease -Pdsot.abis=arm64-v8a,armeabi-v7a`.
     - Copies signed `app-release.apk` → `dsot-vX.Y.Z-android.apk`, computes `.sha256`, uploads via `gh release upload --clobber`, and deletes `$RUNNER_TEMP/dsot-release.jks` in `if: always()`.
- **`.github/workflows/release-docker.yml`** (`permissions: contents: read, packages: write`):
  - Triggers on `push` to `main` (path-filtered to Rust/Web/`Dockerfile`), `release: types: [published]`, and `workflow_dispatch`.
  - Sets up QEMU + Docker Buildx, logs into `ghcr.io` with `GITHUB_TOKEN`, builds & pushes multi-arch **`linux/amd64,linux/arm64`** to `ghcr.io/davidblkx/dsot` with `latest` (on default branch), `X.Y.Z`, `X.Y`, and `sha-<short>` tags + OCI source labels + GHA build cache.

---

## Phase 4: Local Nushell Debug Build Script (`scripts/build-debug.nu`)

**File:** `scripts/build-debug.nu` *(new, executable `#!/usr/bin/env nu`)*

- Subcommands:
  - `nu scripts/build-debug.nu cli` — Builds debug `dsot` binary (`cargo build -p dsot-cli`).
  - `nu scripts/build-debug.nu web` — Builds `apps/web` (`npm run build` + `npm run package:zip`).
  - `nu scripts/build-debug.nu desktop` — Builds `apps/web` + Tauri debug binary/bundle (`npm --prefix apps/desktop run build -- --debug`).
  - `nu scripts/build-debug.nu android [--abis "arm64-v8a"]` — Runs `./gradlew assembleDebug` (defaulting to `arm64-v8a` for fast local phone testing, or custom `--abis`) and prints the resulting debug APK path (and optional `--install` flag to `adb install -r`!).
  - `nu scripts/build-debug.nu all` — Builds all targets and prints a clean summary table of output artifacts.
- Includes clean prerequisite checks (`cargo`, `npm`, `cargo-ndk`, `java`) with actionable error messages if a tool is missing.

---

## Phase 5: Release Runbook (`docs/create-release.md`)

**File:** `docs/create-release.md` *(new)*, `README.md` (link to release runbook)

- Directly adapts `../caviar/docs/create-release.md` for DSOT:
  - Prominent warning: **Never push raw release tags manually** — always publish via GitHub Releases (`gh release create` or Web UI).
  - Release matrix table covering all 5 DSOT artifacts (`dsot-web-vX.Y.Z.zip`, CLI archives, Desktop installers, signed Android APK, GHCR multi-arch Docker image).
  - One-time signing setup guide:
    - Android keystore (`keytool`, backup warning, `gh secret set ANDROID_KEYSTORE_*`)
    - macOS Apple Developer certificate + App Store Connect / notarization secrets (`APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`)
    - Windows Authenticode certificate secrets (`WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD`)
  - Step-by-step release checklist (version bumps across `Cargo.toml`, `apps/web/package.json`, `apps/desktop/src-tauri/tauri.conf.json`, `apps/android/app/build.gradle.kts` `versionCode` + `versionName`; local verification; commit & push without tags; `gh release create vX.Y.Z`; verifying artifacts & retrying failed jobs with `gh workflow run release.yml -f tag=vX.Y.Z`).
  - Local debug build instructions using `nu scripts/build-debug.nu`.
  - Section for AI agents when `gh` CLI / GitHub API access is unavailable.

---

## Verification Matrix

1. **YAML & Action Validation:** Validate all `.github/workflows/*.yml` syntax (and `actionlint` if available).
2. **Android Build & ProGuard Check:** `cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug` passes with the new `signingConfigs`, `proguard-rules.pro`, and `dependenciesInfo` config.
3. **Nushell Script Check:** `nu --ide-check` / `nu scripts/build-debug.nu --help` (if `nu` is installed locally; otherwise syntax verified carefully) + test `cli` and `web` subcommands.
4. **Rust Workspace & Web Checks:** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, and `npm --prefix apps/web run check && test && build`.

---

## Proposed Task Breakdown (`work/tasks/m8/` — After Plan Approval)

1. `001-android-and-desktop-signing-prep.md` — Android `build.gradle.kts` release signing + R8 `proguard-rules.pro` + `DSOT_ANDROID_PROFILE=release` in `scripts/build-android-ffi.sh`, and Desktop `tauri.conf.json` signing readiness.
2. `002-github-ci-workflows.md` — `.github/workflows/ci.yml` (Rust, Web, Desktop) and `.github/workflows/android-ci.yml`.
3. `003-github-release-and-docker-workflows.md` — `.github/workflows/release.yml` (version check, Web zip, CLI matrix, signed Desktop matrix [no Intel Mac], signed Android APK) and `.github/workflows/release-docker.yml` (multi-arch `linux/amd64,linux/arm64` GHCR).
4. `004-nushell-debug-script-and-release-docs.md` — `scripts/build-debug.nu` local debug builder and `docs/create-release.md` (following `../caviar/docs/create-release.md`) + `README.md` link.
