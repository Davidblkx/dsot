# Task 005: Android Settings (`config.toml` Editor) & Dual Logging Controls

- **Milestone Index:** [work/tasks/m7/index.md](./index.md)
- **Parent Plan:** [Plan 007: Milestone 7](../../plans/007-milestone-7-android-and-ffi.md)
- **Depends On:** [Task 002](./002-android-scaffold-theme-and-foldable-chrome.md)

---

## Objective

Implement the native **Settings** screen in `apps/android` backed by `DsotApp.get_config_json()` / `patch_config_json(...)` (comment-preserving `ConfigEditor`), displaying `ConfigWarning` banners, editing device/network/catalog/storage settings without leaking redacted secrets, and exposing **Logcat + `log.file` controls & log file export**.

---

## Files & Modules in Scope

- `apps/android/app/src/main/java/pt/davidpires/dsot/ui/settings/SettingsViewModel.kt` & `SettingsScreen.kt` *(new)* — Material 3 settings sections: **Appearance** (Dark/Light/System + Dynamic Color), **Device & Logging** (`device.name`, `log.level`, enable/disable `log.file` in `filesDir/dsot.log`, "View / Share Log File" via `FileProvider`), **Network** (`enabled`, `relay_enabled`, `relay_urls`, `peer_priority`), **Catalog Providers** (enable/disable Deezer, MusicBrainz, Discogs + Discogs token field), and **Storage Volumes** (local & S3 config).
- `apps/android/app/src/main/java/pt/davidpires/dsot/ui/settings/ConfigPatchBuilder.kt` *(new)* — Pure Kotlin diff builder ensuring untouched fields and redacted secret placeholders (`[REDACTED]`) are never submitted in `patch_config_json`.
- `apps/android/app/src/main/res/xml/file_paths.xml` *(new)* — `FileProvider` path config for sharing the log file cleanly.
- `apps/android/app/src/test/java/pt/davidpires/dsot/ui/settings/ConfigPatchBuilderTest.kt` *(new)* — Unit tests for diff generation and secret redaction safety.

### Explicit Non-Goals

- Do **not** implement Android Auto (Task 006).

---

## Detailed Requirements

1. **Comment-Preserving Config Edits:**
   - Displays any `ConfigWarning`s returned by `get_config_json()` at the top of Settings.
   - `ConfigPatchBuilder` computes minimal JSON patches and omits untouched secret fields so credentials in `config.toml` are never clobbered.
2. **Dual Logging (Logcat + File):**
   - Toggling file logging sets `log.file` to `<filesDir>/dsot.log` (or clears it) via `ConfigEditor` and re-applies/notifies if restart is required.
   - Provides a simple in-app tail viewer (last ~200 lines) and Android Share Sheet export via `FileProvider`.

---

## Acceptance Criteria

- [ ] `ConfigPatchBuilderTest` proves untouched fields and redacted secrets are never included in generated `ConfigPatch` JSON.
- [ ] `SettingsViewModel` unit tests pass against `FakeDsotBackend`.
- [ ] `./gradlew :app:testDebugUnitTest` passes cleanly.

---

## Verification

```bash
cd apps/android && ./gradlew :app:testDebugUnitTest
```
