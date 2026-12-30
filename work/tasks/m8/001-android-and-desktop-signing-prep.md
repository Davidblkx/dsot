# Task 001: Android & Desktop Release Signing Preparation

- **Milestone Index:** [work/tasks/m8/index.md](./index.md)
- **Parent Plan:** [Plan 008: Milestone 8](../../plans/008-milestone-8-ci-and-release-pipelines.md)

---

## Objective

Configure release signing, R8 shrinking/keep rules, F-Droid-friendly APK metadata, and Rust release profile support for Android (`apps/android/app/build.gradle.kts`, `proguard-rules.pro`, `scripts/build-android-ffi.sh`), and ensure Desktop (`apps/desktop/src-tauri/tauri.conf.json`) is ready for macOS Apple Silicon and Windows Authenticode signing.

---

## Files & Modules in Scope

- `apps/android/app/build.gradle.kts` — Add `DSOT_KEYSTORE_*` release `signingConfigs`, `buildTypes.release` (R8 minification, resource shrinking, `vcsInfo.include = false`), `dependenciesInfo { includeInApk = false; includeInBundle = false }`, and pass `DSOT_ANDROID_PROFILE=release` when building release variants (or via `-Pdsot.profile=release`).
- `apps/android/app/proguard-rules.pro` *(new)* — Keep UniFFI/JNA/`NativeSetup`/`rustls-platform-verifier` classes and native methods intact under R8.
- `scripts/build-android-ffi.sh` — Support `DSOT_ANDROID_PROFILE=release` (passes `--release` to `cargo ndk` and strips debug symbols) while defaulting to debug for fast local iteration.
- `apps/desktop/src-tauri/tauri.conf.json` — Verify macOS & Windows bundle settings are clean and ready for Tauri v2 signing env vars.

### Explicit Non-Goals

- Do **not** create or commit any keystore or certificate files.
- Do **not** write GitHub Actions workflow files yet (Tasks 002–003).

---

## Detailed Requirements

1. **Android Signing & Release Config (`apps/android/app/build.gradle.kts`):**
   - Read `DSOT_KEYSTORE_PATH` from `System.getenv("DSOT_KEYSTORE_PATH")`. When set, create `signingConfigs.create("release")` using `DSOT_KEYSTORE_PASSWORD`, `DSOT_KEY_ALIAS`, and `DSOT_KEY_PASSWORD`. When unset, leave `signingConfig = null` (unsigned).
   - In `buildTypes.release`:
     - `isMinifyEnabled = true`
     - `isShrinkResources = true`
     - `proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")`
     - `signingConfig = signingConfigs.findByName("release")`
     - `vcsInfo.include = false`
   - Add `dependenciesInfo { includeInApk = false; includeInBundle = false }`.
   - Support passing `DSOT_ANDROID_PROFILE` (`-Pdsot.profile=release` or env `DSOT_ANDROID_PROFILE=release`) into `buildFfiLibs` so `assembleRelease` bundles release-compiled `libdsot_ffi.so`.
2. **ProGuard Rules (`apps/android/app/proguard-rules.pro`):**
   - Keep `com.sun.jna.**`, `pt.davidpires.dsot.ffi.**`, `pt.davidpires.dsot.data.NativeSetup`, `org.rustls.platformverifier.**`, and `kotlinx.serialization.**` metadata needed at runtime.
3. **FFI Script (`scripts/build-android-ffi.sh`):**
   - Check `DSOT_ANDROID_PROFILE` (`debug` default; if `release`, pass `--release` to `cargo ndk`).

---

## Acceptance Criteria

- [ ] `cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug` passes cleanly with zero warnings/errors.
- [ ] `scripts/build-android-ffi.sh` supports `DSOT_ANDROID_PROFILE=release` and remains shellcheck-clean.
- [ ] `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` pass cleanly.

---

## Verification

```bash
cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```
