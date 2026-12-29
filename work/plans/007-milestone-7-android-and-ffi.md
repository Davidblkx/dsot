# Plan 007: Milestone 7 — UniFFI Bridge (`crates/ffi`) & Native Android App (`apps/android` with Z Fold Adaptive UI + Android Auto Foundation)

- **Status:** Approved
- **Tasks:** [work/tasks/m7/index.md](../tasks/m7/index.md)
- **References:**
  - [README.md](../../README.md) (North Star)
  - [ADR 003: Library-First Hybrid Runtime, Node Modes, and Iroh Relays](../../docs/adr/003-runtime-and-node-topology.md)
  - [ADR 007: Multi-Binary Architecture, HTTP REST API, and Auth](../../docs/adr/007-multi-binary-architecture-http-api-and-auth.md)
  - [Plan 006: Milestone 6 — Web & Desktop Apps](./006-milestone-6-web-and-desktop-apps.md)

## Goal

Expose `dsot-core` cleanly across FFI via **UniFFI (`crates/ffi`)** and build the native **Android app (`apps/android`, Kotlin + Jetpack Compose)** with first-class **Samsung Z Fold adaptive layouts** (cover screen ↔ unfolded tablet + hinge awareness), **Android Auto (`MediaLibraryService`)** library browsing/search foundation, and the full initial DSOT feature set running **in-process** (full offline SQLite + Iroh P2P sync on device).

### Definition of Done

1. `crates/ffi` (`dsot-ffi`) exposes an FFI-safe `DsotApp` facade over `dsot-core` using UniFFI (`uniffi`), generating clean idiomatic Kotlin bindings (`dsot_ffi.kt`) and compiling cleanly for `arm64-v8a`, `armeabi-v7a`, and `x86_64` (emulator) via `cargo-ndk`.
2. `apps/android` builds a native Kotlin + Jetpack Compose app styled from `docs/design/tokens.json` (`DsotTheme` dark/light Material 3 theme coherent with Web & Desktop).
3. **Foldable / Samsung Z Fold Adaptive UI:** Uses Jetpack Compose Material 3 Adaptive (`NavigationSuiteScaffold`, `ListDetailPaneScaffold`, `WindowSizeClass`, and WindowManager `FoldingFeature` hinge posture) so:
   - Folded cover screen (`Compact`) shows bottom navigation and single-pane views.
   - Unfolded inner screen (`Medium`/`Expanded`) seamlessly transitions to a navigation rail + side-by-side List-Detail two-pane layout without losing state or straddling the fold hinge.
4. Supports the full initial feature set natively in-process:
   - **Library & Search** (FTS5 search, Artists → Release Groups → Releases → Tracks, manual create/edit/delete)
   - **Catalog Search & Import** (Deezer / MusicBrainz / Discogs)
   - **Storage Sources & Folder Scanning** (local Android storage / SAF folder registration, volume health/priority status, Scan, Organize dry-run preview & apply, Import folder)
   - **Inbox** (pending/resolved/failed, M4 suggestions, resolve/fail/reopen/delete)
   - **Devices & Sync** (this device info, generate/copy pairing ticket, pair via ticket paste or camera QR scan, on-demand sync)
   - **Settings (`config.toml` Editor & Logs)** (comment-preserving `ConfigEditor` UI, console/Logcat + `log.file` toggle with log export/share)
5. **Android Auto Foundation:** Registers a Media3 `MediaLibraryService` (`DsotMediaLibraryService`) backed directly by `DsotApp` so Android Auto (tested via Desktop Head Unit — DHU) can browse **Artists**, **Albums (Releases)**, and run **Voice/Text Search** over the local DSOT catalog, with a clean `PlaybackDelegate` seam ready for the Playback milestone.

### Explicit Non-Goals (Deferred to Playback / Future)

- Audio playback engine (`ExoPlayer` / `Symphonia` decoding, playback queue, lockscreen media controls, Android Auto audio playback) — **Playback milestone** (M7 wires the `MediaLibraryService` browse/search tree and a stub/no-op `PlaybackDelegate`).
- iOS / Swift bindings — `crates/ffi` UniFFI design is Swift-ready, but iOS app packaging is deferred.
- Play Store release signing / publishing pipeline.

---

## Phase 1: UniFFI Facade Crate (`crates/ffi`)

**Modules:** `crates/ffi/Cargo.toml`, `crates/ffi/src/lib.rs`, `crates/ffi/src/dto.rs`, `crates/ffi/src/app.rs`, `crates/ffi/src/error.rs`

- Add `crates/ffi` (`dsot-ffi`, `crate-type = ["cdylib", "staticlib", "rlib"]`) to `[workspace].members` so `cargo test --workspace` and `cargo clippy --workspace` always verify the FFI layer!
- Use `uniffi` proc-macro attributes (`#[derive(uniffi::Object)]`, `#[derive(uniffi::Record)]`, `#[derive(uniffi::Enum)]`, `#[derive(uniffi::Error)]`) — no hand-maintained `.udl` drift!
- `DsotApp` (`#[derive(uniffi::Object)]`) owns:
  - Internal `tokio::runtime::Runtime` (multi-threaded, bounded worker threads suitable for mobile).
  - `SharedStore`, `DeviceIdentity`, `RwLock<DsotConfig>`, `Option<PathBuf>` (`config_path`), optional `DsotNode` (`Mutex<Option<DsotNode>>`).
- **FFI-safe API surface** (blocking or UniFFI-async methods returning typed `Result<T, FfiError>`):
  - Lifecycle: `DsotApp::open(data_dir: String, config_path: Option<String>)`, `start_network()`, `stop_network()`, `init_logging(level, file_path)` (routes to `android_logger`/stderr + `log.file`).
  - Library & Search: `search(query)`, `list_artists()`, `get_artist(id)`, `create_artist(...)`, `update_artist(...)`, `delete_artist(id)`, `list_release_groups(...)`, `list_releases(...)`, `list_tracks(...)`.
  - Catalog: `catalog_providers()`, `catalog_search(...)`, `catalog_import(release_ref)`.
  - Inbox: `list_inbox(status)`, `create_inbox(...)`, `resolve_inbox(...)`, `fail_inbox(...)`, `reopen_inbox(...)`, `delete_inbox(...)`.
  - Storage & Files: `storage_status()`, `storage_scan(volumes, force_prune)`, `storage_organize(volume, dry_run, write_tags)`, `list_files(...)`, `import_directory(...)`, `cache_stats()`, `cache_prune()`.
  - Devices & Sync: `device_info()`, `list_devices()`, `create_pairing_ticket()`, `pair_device(ticket)`, `unpair_device(id)`, `sync_now(target)`.
  - Config: `get_config()` (JSON string of redacted `DsotConfig` + `warnings`), `patch_config(patch_json: String)` (calls `ConfigEditor::apply`).
- Build helper script `scripts/build-android-ffi.sh`:
  - Uses `cargo-ndk` to build `libdsot_ffi.so` into `apps/android/app/src/main/jniLibs/{arm64-v8a,armeabi-v7a,x86_64}/`.
  - Runs `uniffi-bindgen generate --library ... --language kotlin --out-dir apps/android/app/src/main/java/`.

---

## Phase 2: Android App Scaffold, Theme & Z Fold Adaptive Navigation (`apps/android`)

**Directory:** `apps/android/` (Gradle Kotlin DSL, minSdk 26 / targetSdk 35, Jetpack Compose BOM + Material 3 + `material3-adaptive` + `androidx.window`)

- **Theme (`ui/theme/DsotTheme.kt`):** Implements exact dark/light palette, typography, spacing, and shapes from `docs/design/tokens.json` with optional Dynamic Color toggle in Settings.
- **Repository & DI (`data/DsotRepository.kt`):**
  - Singleton wrapper around `DsotApp` initialized in `DsotApplication` using `context.filesDir` as default `data_dir` and `context.filesDir/config.toml`.
  - Runs all FFI calls on `Dispatchers.IO`, exposing Kotlin `StateFlow` / `Result<T>` to Compose ViewModels.
- **Z Fold & Foldable Adaptive Chrome (`ui/DsotAppScaffold.kt`):**
  - `NavigationSuiteScaffold` automatically renders:
    - **Compact (Z Fold cover screen / standard phone):** Bottom Navigation Bar (`Library`, `Catalog`, `Storage`, `Inbox`, `Sync`, overflow/top action for `Settings`).
    - **Medium / Expanded (Z Fold unfolded / tablet / landscape):** Left Navigation Rail.
  - `ListDetailPaneScaffold` for master-detail screens (`Library` = Artists list ↔ Artist/Releases/Tracks detail; `Inbox` = Items list ↔ Resolution detail; `Storage` = Volumes list ↔ Scan/Organize/Import controls), honoring `WindowAdaptiveInfo` and `FoldingFeature` hinge bounds so content never splits awkwardly across the crease!
  - Preserves selected item and scroll state across fold/unfold configuration changes via `rememberSaveable` / `ViewModel`.

---

## Phase 3: Native Android Feature Screens

1. **Library & Search (`ui/library/`):** Search bar with FTS5 results, Artists list + detail pane (aliases, release groups, releases, tracks), and add/edit dialogs.
2. **Catalog Search & Import (`ui/catalog/`):** Provider filter chips (`All`, `Deezer`, `MusicBrainz`, `Discogs`), search results list, one-click import with Snackbar confirmation.
3. **Storage & Folder Scanning (`ui/storage/`):**
   - Volume cards with health badge, priority, and mode.
   - Android folder picker (`ActivityResultContracts.OpenDocumentTree` / local app music folder / granted shared storage path) to register a local volume and run **Scan**, **Organize** (with dry-run preview sheet), and **Import Folder**.
   - Note on Android scoped storage: clearly document and support both app-managed music directory (`getExternalFilesDir(Environment.DIRECTORY_MUSIC)`) and user-granted shared storage folders (`MANAGE_EXTERNAL_STORAGE` optional power-user toggle or SAF sync copy into managed folder).
4. **Inbox (`ui/inbox/`):** Pending/Resolved/Failed tabs, M4 release suggestions, one-click resolve/fail/reopen/delete, quick capture FAB.
5. **Devices & Sync (`ui/devices/`):** Device identity card, Generate Pairing Ticket (with share sheet & QR display), Pair Device (paste ticket), paired device list, and Sync Now with progress indicator and stats.
6. **Settings & Logs (`ui/settings/`):**
   - Displays `ConfigWarning` banners.
   - Native Material 3 settings sections backed by `DsotApp.get_config()` / `patch_config(...)` (device name, log level + `log.file` toggle + "Share Log File" action, network/relays, catalog providers & Discogs token, storage volumes).

---

## Phase 4: Android Auto Foundation (`MediaLibraryService`)

**Modules:** `apps/android/app/src/main/java/pt/davidpires/dsot/auto/DsotMediaLibraryService.kt`, `res/xml/automotive_app_desc.xml`

- Add `androidx.media3:media3-session` dependency.
- Declare `DsotMediaLibraryService` in `AndroidManifest.xml` with `androidx.media3.session.MediaLibraryService` intent filter and `<meta-data android:name="com.google.android.gms.car.application" android:resource="@xml/automotive_app_desc" />`.
- Implement `MediaLibrarySession.Callback`:
  - `onGetLibraryRoot` → Root node (`"root"`).
  - `onGetChildren("root")` → Top-level browsable tabs: **Artists** (`"artists"`), **Albums** (`"albums"`).
  - `onGetChildren("artists")` → Lists artists from `DsotRepository` (browsable `MediaItem`s).
  - `onGetChildren("artist:<id>")` → Lists releases/albums for that artist.
  - `onGetChildren("release:<id>")` → Lists tracks for that release (playable `MediaItem`s with title, artist, album, duration metadata).
  - `onSearch` / `onGetSearchResult` → Queries `DsotRepository.search(query)` (FTS5!) and returns matching playable/browsable `MediaItem`s.
- Attach a minimal placeholder `Player` / `PlaybackDelegate` interface so the Playback milestone simply drops in `ExoPlayer` without rewriting any Android Auto browse/search code!

---

## Verification Matrix

1. **Rust FFI Tests (`cargo test --workspace`):** Comprehensive Rust integration tests inside `crates/ffi` exercising every `DsotApp` method (CRUD, FTS5 search, mock catalog import, inbox, storage scan, config patch) offline with zero clippy warnings.
2. **Kotlin Binding & Android Unit Tests:** `./gradlew :app:testDebugUnitTest` testing ViewModels, `DsotMediaLibraryService` browse/search tree (`onGetChildren`, `onSearch`), and `ConfigPatch` JSON serialization.
3. **Foldable Adaptive UI Tests:** Compose UI tests (`WindowAdaptiveInfo` simulated `Compact` vs `Expanded` / tabletop hinge) verifying bottom bar ↔ nav rail and single-pane ↔ List-Detail transitions.
4. **Android Auto Smoke Verification:** Documented verification steps with Android Auto Desktop Head Unit (DHU) browsing Artists, Albums, and Search.

---

## Proposed Task Breakdown (`work/tasks/m7/` — After Plan Approval)

1. `001-uniffi-core-facade.md` — `crates/ffi` (`dsot-ffi`) UniFFI crate, `DsotApp` facade covering all M1–M5 `dsot-core` services, Rust integration tests, and `scripts/build-android-ffi.sh`.
2. `002-android-scaffold-theme-and-foldable-chrome.md` — `apps/android` Gradle + Compose project, `DsotTheme` from `tokens.json`, `DsotRepository`, and Z Fold adaptive `NavigationSuiteScaffold` + `ListDetailPaneScaffold` chrome.
3. `003-android-library-search-and-catalog.md` — Native Library (Artists/Releases/Tracks + FTS5 Search) and multi-provider Catalog Search & Import screens.
4. `004-android-storage-inbox-and-devices.md` — Storage volumes & scan/organize/import, Inbox triage, and Device pairing & Sync screens.
5. `005-android-settings-and-logging.md` — Comment-preserving `config.toml` Settings UI, `ConfigWarning` banners, and Logcat + `log.file` viewer/export.
6. `006-android-auto-media-library-service.md` — Media3 `DsotMediaLibraryService` (`onGetLibraryRoot`, `onGetChildren`, `onSearch`), `automotive_app_desc.xml`, unit tests, and DHU verification guide.
