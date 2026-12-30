# Task 003: Signed GitHub Release & Multi-Arch GHCR Docker Workflows

- **Milestone Index:** [work/tasks/m8/index.md](./index.md)
- **Parent Plan:** [Plan 008: Milestone 8](../../plans/008-milestone-8-ci-and-release-pipelines.md)
- **Depends On:** [Task 001](./001-android-and-desktop-signing-prep.md)

---

## Objective

Create `.github/workflows/release.yml` (triggered by published GitHub Releases + `workflow_dispatch` retry by tag) to build, sign, checksum, and attach **Web UI zip**, **CLI binaries**, **Desktop installers (no Intel Mac)**, and **signed Android APK** to the GitHub Release, plus `.github/workflows/release-docker.yml` to publish multi-arch (`linux/amd64`, `linux/arm64`) Docker images to GHCR (`ghcr.io/davidblkx/dsot`).

---

## Files & Modules in Scope

- `.github/workflows/release.yml` *(new)*
- `.github/workflows/release-docker.yml` *(new)*

### Explicit Non-Goals

- Do **not** trigger `.github/workflows/release.yml` on raw tag pushes (`push: tags:`) — releases MUST go through GitHub Releases (`release: types: [published]`) + `workflow_dispatch`.
- Do **not** build Intel macOS (`x86_64-apple-darwin`) for CLI or Desktop.

---

## Detailed Requirements

### 1. `.github/workflows/release.yml`

- Triggers:
  - `release: types: [published]`
  - `workflow_dispatch` with required input `tag` (e.g. `v0.1.0`) for re-running failed release jobs.
- `permissions: contents: write`, `concurrency: { group: release-${{ github.event.release.tag_name || inputs.tag }}, cancel-in-progress: false }`.
- **Job `verify-version` (`ubuntu-latest`):**
  - Checks out `refs/tags/${TAG}`.
  - Verifies `TAG` matches `^v[0-9]+\.[0-9]+\.[0-9]+$`.
  - Extracts version `X.Y.Z` and verifies it matches:
    - `[workspace.package].version` in `Cargo.toml`
    - `"version"` in `apps/web/package.json`
    - `"version"` in `apps/desktop/src-tauri/tauri.conf.json`
    - `versionName` in `apps/android/app/build.gradle.kts`
- **Job `web` (`needs: verify-version`, `ubuntu-latest`):**
  - Builds `apps/web` (`npm ci && npm run package:zip`), verifies `apps/web/dist-bundle/dsot-web-vX.Y.Z.zip` and `.sha256` exist, and uploads both via `gh release upload "$TAG" ... --clobber`.
- **Job `cli` (`needs: verify-version`, matrix):**
  - `x86_64-unknown-linux-gnu` (`ubuntu-latest`) → `dsot-vX.Y.Z-linux-x86_64.tar.gz` + `.sha256`
  - `aarch64-unknown-linux-gnu` (`ubuntu-24.04-arm`) → `dsot-vX.Y.Z-linux-aarch64.tar.gz` + `.sha256`
  - `aarch64-apple-darwin` (`macos-latest`) → `dsot-vX.Y.Z-macos-aarch64.tar.gz` + `.sha256`
  - `x86_64-pc-windows-msvc` (`windows-latest`) → `dsot-vX.Y.Z-windows-x86_64.zip` + `.sha256`
  - Uploads each archive + `.sha256` via `gh release upload "$TAG" ... --clobber`.
- **Job `desktop` (`needs: verify-version`, matrix: Linux `ubuntu-latest`, macOS Apple Silicon `macos-latest`, Windows `windows-latest`):**
  - Installs WebKitGTK deps on Linux, Node 22 + Rust stable, builds `apps/web`, installs `apps/desktop` deps.
  - Passes Apple signing/notarization secrets (`APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`) on macOS and Windows Authenticode signing secrets (`WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD` — decoding base64 cert into `$RUNNER_TEMP` and deleting in `if: always()` if present) on Windows; builds with Tauri v2, computes `.sha256` for each produced installer (`.deb`, `.AppImage`, `.dmg`, `.msi`/`.exe`), and uploads via `gh release upload "$TAG" ... --clobber`.
- **Job `android` (`needs: verify-version`, `ubuntu-latest`):**
  - Sets up Rust (`aarch64-linux-android`, `armv7-linux-androideabi`), `cargo-ndk`, JDK 17, and `gradle/actions/setup-gradle@v4` with **`cache-disabled: true`**.
  - Validates `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD` secrets (failing clearly with pointer to `docs/create-release.md` if missing).
  - Decodes keystore with `umask 077` to `$RUNNER_TEMP/dsot-release.jks`.
  - Runs `DSOT_KEYSTORE_PATH="$RUNNER_TEMP/dsot-release.jks" DSOT_ANDROID_PROFILE=release ./gradlew :app:assembleRelease -Pdsot.abis=arm64-v8a,armeabi-v7a` inside `apps/android`.
  - Copies signed `app-release.apk` → `dist/dsot-$TAG-android.apk`, computes `dist/dsot-$TAG-android.apk.sha256`, uploads via `gh release upload "$TAG" ... --clobber`.
  - Deletes `$RUNNER_TEMP/dsot-release.jks` in `if: always()`.

### 2. `.github/workflows/release-docker.yml`

- Triggers:
  - `push` to `main` (path-filtered to `Cargo.toml`, `Cargo.lock`, `crates/**`, `apps/cli/**`, `apps/web/**`, `Dockerfile`, `.github/workflows/release-docker.yml`)
  - `release: types: [published]`
  - `workflow_dispatch`
- `permissions: { contents: read, packages: write }`.
- Uses `docker/setup-qemu-action@v3`, `docker/setup-buildx-action@v3`, `docker/login-action@v3` (`ghcr.io` with `GITHUB_TOKEN`), `docker/metadata-action@v5`, and `docker/build-push-action@v6` with `platforms: linux/amd64,linux/arm64`, pushing `ghcr.io/davidblkx/dsot` (`latest` on default branch, `X.Y.Z`, `X.Y`, `sha-<short>`) + OCI labels + GHA cache.

---

## Acceptance Criteria

- [ ] `.github/workflows/release.yml` and `.github/workflows/release-docker.yml` parse cleanly as valid YAML and follow all security/signing rules (`umask 077`, `if: always()` cleanup, `cache-disabled: true` on signed Android build).
- [ ] Zero Intel macOS (`x86_64-apple-darwin`) targets in any workflow.
- [ ] Web bundle filename matches `dsot-web-v<version>.zip` + `.sha256` expected by `dsot web install`.

---

## Verification

```bash
python3 -c 'import yaml, glob; [yaml.safe_load(open(p)) for p in glob.glob(".github/workflows/*.yml")]; print("YAML OK")'
```
