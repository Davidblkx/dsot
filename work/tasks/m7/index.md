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
| [ ] | [001-uniffi-core-facade.md](./001-uniffi-core-facade.md) | `crates/ffi` (`dsot-ffi`) UniFFI crate, `DsotApp` facade covering M1–M5 `dsot-core` services, offline Rust tests, and `scripts/build-android-ffi.sh` | M5 complete |
| [ ] | [002-android-scaffold-theme-and-foldable-chrome.md](./002-android-scaffold-theme-and-foldable-chrome.md) | `apps/android` Gradle + Compose scaffold, `DsotTheme` from `tokens.json`, `DsotRepository`, and Z Fold adaptive `NavigationSuiteScaffold` + `ListDetailPaneScaffold` chrome | 001, M6 Task 001 (`tokens.json`) |
| [ ] | [003-android-library-search-and-catalog.md](./003-android-library-search-and-catalog.md) | Native Library (Artists/Releases/Tracks + FTS5 Search) and Catalog Search & Import screens with List-Detail foldable panes | 002 |
| [ ] | [004-android-storage-inbox-and-devices.md](./004-android-storage-inbox-and-devices.md) | Storage volumes & scan/organize/import, Inbox triage, and Device pairing & Sync screens | 002 |
| [ ] | [005-android-settings-and-logging.md](./005-android-settings-and-logging.md) | Comment-preserving `config.toml` Settings UI, `ConfigWarning` banners, and Logcat + `log.file` viewer/export | 002 |
| [ ] | [006-android-auto-media-library-service.md](./006-android-auto-media-library-service.md) | Media3 `DsotMediaLibraryService` (`onGetLibraryRoot`, `onGetChildren`, `onSearch`), `automotive_app_desc.xml`, unit tests, and DHU verification guide | 003 |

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
