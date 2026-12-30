# Task 004: Local Nushell Debug Builder (`scripts/build-debug.nu`) & Release Runbook (`docs/create-release.md`)

- **Milestone Index:** [work/tasks/m8/index.md](./index.md)
- **Parent Plan:** [Plan 008: Milestone 8](../../plans/008-milestone-8-ci-and-release-pipelines.md)

---

## Objective

Create the local Nushell debug build script (`scripts/build-debug.nu`) for fast local CLI/Web/Desktop/Android debug builds, write `docs/create-release.md` adapting `../caviar/docs/create-release.md`'s release governance for DSOT, and link it from `README.md`.

---

## Files & Modules in Scope

- `scripts/build-debug.nu` *(new, executable `chmod +x`)* — Nushell script with subcommands `cli`, `web`, `desktop`, `android`, and `all`.
- `docs/create-release.md` *(new)* — Complete DSOT release runbook covering GitHub Release rules, one-time signing setup (Android keystore, macOS Apple cert/notarization, Windows Authenticode cert), version bump checklist, verification commands, `gh release create` / Web UI steps, workflow retries, local debug builds, and AI agent rules when `gh` is unavailable.
- `README.md` — Add a concise link to `docs/create-release.md` and `nu scripts/build-debug.nu`.

### Explicit Non-Goals

- Do **not** commit any actual keystores, certificates, or `.env` files.

---

## Detailed Requirements

### 1. Local Nushell Debug Builder (`scripts/build-debug.nu`)

- Starts with `#!/usr/bin/env nu` and uses modern Nushell syntax (`def main`, `def "main cli"`, `def "main web"`, `def "main desktop"`, `def "main android"`, `def "main all"`).
- Subcommands:
  - `main cli`: checks `cargo`, runs `cargo build -p dsot-cli`, prints path to `target/debug/dsot`.
  - `main web`: checks `npm`, runs `npm --prefix apps/web run build` and `npm --prefix apps/web run package:zip`, prints path to `apps/web/dist` and `apps/web/dist-bundle/dsot-web-v*.zip`.
  - `main desktop`: builds `apps/web`, runs `npm --prefix apps/desktop run build -- --debug` (or `cargo build --manifest-path apps/desktop/src-tauri/Cargo.toml`), prints output path.
  - `main android [--abis: string = "arm64-v8a", --install]`: checks `cargo-ndk` & `java`, runs `./gradlew :app:assembleDebug -Pdsot.abis=$abis` in `apps/android`, prints APK path (`apps/android/app/build/outputs/apk/debug/app-debug.apk`), and if `--install` is passed runs `adb install -r <apk>`.
  - `main all [--abis: string = "arm64-v8a"]`: builds `cli`, `web`, `desktop`, and `android` and prints a clean Nushell table of target → artifact path.
- Checks required tools (`which cargo | is-empty`, etc.) and fails with a clear `error make` message if missing.

### 2. Release Runbook (`docs/create-release.md`)

- Prominent `[!IMPORTANT]` banner: **Never create and push release tags manually** (`git tag` + `git push`). Always publish via GitHub Releases (`gh release create` or Web UI) so GitHub creates the tag and triggers `.github/workflows/release.yml` + `release-docker.yml`.
- **Release Matrix** table listing all 5 artifacts (`dsot-web-vX.Y.Z.zip`, CLI archives, Desktop installers [Linux, macOS Apple Silicon, Windows], signed Android APK, GHCR multi-arch Docker image).
- **One-time signing setup** section with exact commands to generate & store:
  - Android keystore (`keytool`, backup warning, `gh secret set ANDROID_KEYSTORE_*`)
  - macOS Apple Developer signing & notarization (`APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`)
  - Windows Authenticode certificate (`WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD`)
- **Step-by-step release procedure:**
  1. Verify branch is clean & synced
  2. Bump version across `Cargo.toml`, `apps/web/package.json`, `apps/desktop/src-tauri/tauri.conf.json`, and `apps/android/app/build.gradle.kts` (`versionCode` + `versionName`)
  3. Run local verification checks (Rust, Web, Desktop, Android)
  4. Commit & push version bump (no tags; wait for CI)
  5. Publish via `gh release create vX.Y.Z ...` or GitHub Web UI
  6. Verify uploaded assets & GHCR multi-arch image (plus `gh workflow run release.yml -f tag=vX.Y.Z` retry command)
- **Local Debug Builds** section showing `nu scripts/build-debug.nu` examples.
- **Agent Rule** section (matching Caviar): if `gh` CLI / GitHub API access is unavailable, never fall back to `git tag` + `git push`; stop and hand the maintainer the exact `gh release create` command and release notes.

---

## Acceptance Criteria

- [x] `scripts/build-debug.nu` is executable, syntactically valid Nushell (verified with `nu` if installed; otherwise carefully checked), and cleanly implements `cli`, `web`, `desktop`, `android`, and `all`.
- [x] `docs/create-release.md` covers all 5 artifacts, signing secrets, version bump files, retry commands, local debug builds, and agent rules.
- [x] `README.md` links to `docs/create-release.md` and `scripts/build-debug.nu`.

---

## Verification

```bash
# If Nushell is installed:
nu scripts/build-debug.nu --help
nu scripts/build-debug.nu cli
```
