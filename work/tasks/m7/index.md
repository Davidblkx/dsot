# Milestone 7 (`m7`) — Task Index & Implementation Log

- **Parent Plan:** [Plan 007: Milestone 7 — UniFFI Bridge (`crates/ffi`) & Native Android App (`apps/android`)](../../plans/007-milestone-7-android-and-ffi.md)
- **Prerequisite Milestone:** [Milestone 6 (`m6`)](../m6/index.md) (specifically `docs/design/tokens.json` and Milestone 5's `ConfigEditor` + dual logging)
- **Relevant ADRs:**
  - [ADR 003: Library-First Hybrid Runtime, Node Modes, and Iroh Relays](../../../docs/adr/003-runtime-and-node-topology.md)
  - [ADR 007: Multi-Binary Architecture, HTTP REST API, and Auth](../../../docs/adr/007-multi-binary-architecture-http-api-and-auth.md)

---

## Instructions for Implementors

Before writing code for any task in `work/tasks/m7/`:

1. **Read context first:** Review [README.md](../../../README.md), [AGENTS.md](../../../AGENTS.md), [ADR 007](../../../docs/adr/007-multi-binary-architecture-http-api-and-auth.md), `docs/design/tokens.json` (created in M6 Task 001), and your specific task file.
2. **Check the Spec Changes & Deviations Log below** *before* starting.
3. **Respect architecture & hygiene boundaries:**
   - `crates/ffi` (`dsot-ffi`) IS part of `[workspace].members` so `cargo test --workspace` and `cargo clippy --workspace` continuously test and lint the FFI facade!
   - Keep `crates/core` completely free of `uniffi` / Android-specific dependencies (`crates/ffi` is the thin FFI adapter).
   - Keep `crates/ffi/src/*.rs` compliant with workspace guardrails (≤ 300 prod lines/file, ≤ 80 lines/fn, cognitive complexity ≤ 15, ≤ 6 args, zero `unwrap`/`expect`/`panic` in prod).
   - Keep `apps/android` strictly native Kotlin + Jetpack Compose + Material 3 Adaptive (`NavigationSuiteScaffold`, `ListDetailPaneScaffold`, `FoldingFeature` hinge awareness for Samsung Z Fold) and Media3 `MediaLibraryService` for Android Auto.
   - Never leak SQLite or Iroh internals across FFI; keep all business logic in `dsot-core`.
4. **Verify before finishing:**
   - Rust workspace: `cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings`
   - Android (Tasks 002–006): `cd apps/android && ./gradlew :app:testDebugUnitTest`
5. **Update this index when done:**
   - Mark your task's status in the table below (`[ ]` → `[x]`).
   - Log any intentional deviation in the **Spec Changes & Deviations Log** below.
   - Do **not** commit or push unless the user explicitly asks you to.

---

## Task Checklist & Dependency Order

> Tasks **003**, **004**, **005**, and **006** can run in parallel once **002** is complete!

| Done | Task | Summary | Depends On |
| :---: | --- | --- | --- |
| [x] | [001-uniffi-core-facade.md](./001-uniffi-core-facade.md) | `crates/ffi` (`dsot-ffi`) UniFFI crate, `DsotApp` facade covering M1–M5 `dsot-core` services, offline Rust tests, and `scripts/build-android-ffi.sh` | M5 complete |
| [x] | [002-android-scaffold-theme-and-foldable-chrome.md](./002-android-scaffold-theme-and-foldable-chrome.md) | `apps/android` Gradle + Compose scaffold, `DsotTheme` from `tokens.json`, `DsotRepository`, and Z Fold adaptive `NavigationSuiteScaffold` + `ListDetailPaneScaffold` chrome | 001, M6 Task 001 (`tokens.json`) |
| [x] | [003-android-library-search-and-catalog.md](./003-android-library-search-and-catalog.md) | Native Library (Artists/Releases/Tracks + FTS5 Search) and Catalog Search & Import screens with List-Detail foldable panes | 002 |
| [x] | [004-android-storage-inbox-and-devices.md](./004-android-storage-inbox-and-devices.md) | Storage volumes & scan/organize/import, Inbox triage, and Device pairing & Sync screens | 002 |
| [x] | [005-android-settings-and-logging.md](./005-android-settings-and-logging.md) | Comment-preserving `config.toml` Settings UI, `ConfigWarning` banners, and Logcat + `log.file` viewer/export | 002 |
| [x] | [006-android-auto-media-library-service.md](./006-android-auto-media-library-service.md) | Media3 `DsotMediaLibraryService` (`onGetLibraryRoot`, `onGetChildren`, `onSearch`), `automotive_app_desc.xml`, unit tests, and DHU verification guide | 003 |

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

### Task 001 — FFI facade
- **Spec said:** `DsotApp` holds store, identity, configuration and node; `list_releases`, and so on, for the library; the script writes into `src/main` of the app.
- **Implemented instead:** `DsotApp` holds one `dsot_core::app::App` and a Tokio runtime. `open` has a third parameter for the name of the device, as Android has no host name. `get_release`, `get_recording` and `delete_release` were added for the screens. Errors have a variant per `ErrorKind`. The generated Kotlin code and libraries go to `apps/android/app/build/generated/ffi`, and Gradle runs the script itself.
- **Why:** All interfaces share one implementation (see M5 and M6). Generated files in `src/main` could be outdated without anybody noticing.
- **Also needed:** `crates/ffi/src/android.rs` gives the application context to `iroh` (name servers) and `rustls-platform-verifier` (certificates). Without it, every HTTPS request fails on Android. It is the only `unsafe` code. The app includes the Kotlin half of `rustls-platform-verifier`, in the version of `Cargo.lock`.
- **Impact on downstream tasks:** `NativeSetup.install(context)` has to be called before `DsotApp.open`.

### Task 002 — Scaffold
- **Spec said:** Newest AndroidX libraries; `FoldingFeature` through `WindowInfoTracker`.
- **Implemented instead:** The newest versions that build with platform 36. The fold comes from `currentWindowAdaptiveInfo()`, which uses `WindowInfoTracker`. Panes avoid the fold also if it is flat, and there are two from 600 dp on, as the inner screen of a Z Fold is not "expanded". After folding or unfolding, `ListDetail` updates the panes itself.
- **Why:** Platform 37 is not needed for anything. The navigator of `adaptive` 1.2.0 only applies another number of panes with the next navigation.
- **Impact on downstream tasks:** Use `ListDetail` for screens with panes.

### Task 004 — Storage, inbox and devices
- **Spec said:** Registering folders of the shared storage, optionally with `MANAGE_EXTERNAL_STORAGE`; a QR code and scanner for tickets (plan only).
- **Implemented instead:** A picked folder is copied into the app, and the copies are moved into the volume. Albums that go to the inbox keep their copies until they are resolved. Tickets can be copied, shared and pasted, but not scanned.
- **Why:** Android gives access to a picked folder only through its own API, not as files, and access to all files is refused by the Play Store for most apps. QR codes would need a camera permission and two more libraries.
- **Impact on downstream tasks:** None.

### Task 005 — Settings and logging
- **Spec said:** The log is `<filesDir>/dsot.log`.
- **Implemented instead:** It is `<filesDir>/logs/dsot.log`. Saved settings are used at once by opening the library again, except for those of the log, which need a restart of the app. The log can be cleared.
- **Why:** The `FileProvider` can only share the `logs` folder, and never the library or its keys. A process can only set up its log once.
- **Impact on downstream tasks:** None.

### Task 006 — Android Auto
- **Spec said:** A placeholder player.
- **Implemented instead:** `NoPlayback` makes a player that takes tracks and answers that they cannot be played yet. The service only accepts the app itself, Android Auto, Android Automotive and trusted system apps. `MEDIA_PLAY_FROM_SEARCH` is not registered.
- **Why:** The service has to be open to other apps, but the library is private. "Play … on DSOT" would not do anything.
- **Impact on downstream tasks:** The Playback milestone replaces `NoPlayback`, registers `MEDIA_PLAY_FROM_SEARCH`, and has to request the permissions for playing in the background.

### Verification
- Unit tests in Rust and Kotlin, lint, and the tests in `androidTest` on an emulator with Android 16 (x86_64).
- By hand in the emulator, with the screen sizes of a Z Fold: search and import from Deezer, import of a picked folder, pairing and sync with `dsot` on Linux, and settings.
- Not verified: a real phone or foldable (ARM libraries were only compiled), a car or the Desktop Head Unit, and older versions of Android.
