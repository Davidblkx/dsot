# Task 002: Android Scaffold, Shared `DsotTheme` & Z Fold Adaptive Chrome

- **Milestone Index:** [work/tasks/m7/index.md](./index.md)
- **Parent Plan:** [Plan 007: Milestone 7](../../plans/007-milestone-7-android-and-ffi.md)
- **Depends On:** [Task 001](./001-uniffi-core-facade.md), Milestone 6 Task 001 (`docs/design/tokens.json`)

---

## Objective

Scaffold the native Kotlin + Jetpack Compose Android app under `apps/android/`, implement `DsotTheme` from `docs/design/tokens.json`, wrap `DsotApp` in `DsotRepository`, and build the **Samsung Z Fold & Foldable Adaptive Navigation Chrome** (`NavigationSuiteScaffold`, `ListDetailPaneScaffold`, and `FoldingFeature` hinge awareness).

---

## Files & Modules in Scope

- `apps/android/settings.gradle.kts`, `build.gradle.kts`, `gradle.properties`, `app/build.gradle.kts`, `gradle/libs.versions.toml` *(new)* — Gradle Kotlin DSL (minSdk 26, targetSdk 35, Compose BOM, Material 3, `material3-adaptive`, `material3-adaptive-navigation-suite`, `androidx.window`, JNA for UniFFI, `kotlinx-serialization-json`).
- `apps/android/app/src/main/AndroidManifest.xml` *(new)* — Application entry, `MainActivity` with `android:configChanges` / resizeableActivity support for fold/unfold continuity, internet + network permissions.
- `apps/android/app/src/main/java/pt/davidpires/dsot/DsotApplication.kt` *(new)* — Initializes `DsotRepository` with `filesDir` and `filesDir/config.toml`.
- `apps/android/app/src/main/java/pt/davidpires/dsot/data/DsotRepository.kt` *(new)* — Coroutine (`Dispatchers.IO`) wrapper around UniFFI `DsotApp` behind a testable `DsotBackend` interface (so JVM unit tests run cleanly without loading native `.so`!).
- `apps/android/app/src/main/java/pt/davidpires/dsot/ui/theme/DsotTheme.kt` *(new)* — Dark & Light Material 3 `ColorScheme`, `Typography`, and `Shapes` matching `docs/design/tokens.json` + optional Dynamic Color flag.
- `apps/android/app/src/main/java/pt/davidpires/dsot/ui/DsotAppScaffold.kt` *(new)* — `NavigationSuiteScaffold` switching automatically between Bottom Navigation Bar (Z Fold cover screen / Compact) and Navigation Rail (Z Fold unfolded / Medium & Expanded), with `WindowAdaptiveInfo` + `FoldingFeature` posture helpers and placeholder screens for Tasks 003–005.

### Explicit Non-Goals

- Do **not** implement the full feature screens yet (Tasks 003–005).
- Do **not** implement Android Auto `MediaLibraryService` yet (Task 006).

---

## Detailed Requirements

1. **Testable Backend Seam:**
   - Define `interface DsotBackend` implemented by `UniFfiDsotBackend(app: DsotApp)` in production and `FakeDsotBackend` in unit tests, so `./gradlew :app:testDebugUnitTest` runs fast on any JVM host!
2. **Z Fold / Foldable Continuity:**
   - Use `currentWindowAdaptiveInfo()` (`NavigationSuiteScaffoldDefaults.calculateFromAdaptiveInfo`) and `androidx.window.layout.WindowInfoTracker` to respect hinge bounds and keep selected destination + pane state intact across fold/unfold transitions.
3. **Coherent Visual Identity:**
   - Colors, typography hierarchy, and semantic status tokens (healthy/degraded/offline, accent, surfaces) must match `docs/design/tokens.json` while using idiomatic Material 3 components.

---

## Acceptance Criteria

- [ ] `apps/android` Gradle project structure is complete and compiles Kotlin sources cleanly (`./gradlew :app:testDebugUnitTest` passes with `FakeDsotBackend` unit tests).
- [ ] `DsotTheme` implements dark & light palettes matching `docs/design/tokens.json`.
- [ ] `DsotAppScaffold` adapts navigation chrome between `Compact` (bottom bar) and `Medium`/`Expanded` (navigation rail) cleanly.

---

## Verification

```bash
cd apps/android && ./gradlew :app:testDebugUnitTest
```
