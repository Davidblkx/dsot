# Milestone 11 (`m11`) — Task Index & Implementation Log

- **Parent Plan:** [Plan 011: Milestone 11 — Desktop Automatic Updates (Tauri v2 Updater)](../../plans/011-milestone-11-desktop-auto-updates.md)
- **Relevant ADRs:**
  - [ADR 007: Multi-Binary Architecture, HTTP REST API, and Auth](../../../docs/adr/007-multi-binary-architecture-http-api-and-auth.md)

---

## Instructions for Implementors

Before writing code for any task in `work/tasks/m11/`:

1. **Read context first:** Review [README.md](../../../README.md), [AGENTS.md](../../../AGENTS.md), [Plan 011](../../plans/011-milestone-11-desktop-auto-updates.md), [docs/create-release.md](../../../docs/create-release.md), and your specific task file.
2. **Check the Spec Changes & Deviations Log below** *before* starting.
3. **Respect architecture & security guardrails:**
   - Never commit private signing keys (`~/.tauri/dsot.key`) or passwords—only the public key belongs in `apps/desktop/src-tauri/tauri.conf.json`.
   - Keep `crates/core` completely free of Tauri/updater dependencies.
   - Keep `apps/web` transport-agnostic behind `DsotClient` (`capabilities.supportsUpdates === true` on Desktop, `false` in Web mode).
   - Always close `DesktopState` (`state.close().await`) **before** installing an update and calling `app.restart()` so SQLite WAL and `data_dir` locks are released cleanly.
   - Keep Rust code in `apps/desktop/src-tauri/src/` clean and modular (≤ 300 prod lines/file, ≤ 80 lines/fn, zero `unwrap`/`expect`/`panic` in prod).
4. **Verify before finishing:**
   ```bash
   cargo clippy --locked --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings
   cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
   npm --prefix apps/web run check && npm --prefix apps/web run test && npm --prefix apps/web run build
   cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings
   ```
5. **Update this index when done:**
   - Mark your task's status in the table below (`[ ]` → `[x]`).
   - Log any intentional deviation in the **Spec Changes & Deviations Log** below.
   - Do **not** commit or push unless the user explicitly asks you to.

---

## Task Checklist & Dependency Order

> Task **003** can run in parallel with **002** once **001** is complete!

| Done | Task | Summary | Depends On |
| :---: | --- | --- | --- |
| [x] | [001-tauri-updater-plugin-and-commands.md](./001-tauri-updater-plugin-and-commands.md) | `tauri-plugin-updater` + `tauri-plugin-process`, `tauri.conf.json` pubkey/endpoints, `commands/updater.rs` (incl. Linux `.deb` detection & clean `DesktopState::close()`), unit tests | — |
| [x] | [002-desktop-update-ui-and-settings.md](./002-desktop-update-ui-and-settings.md) | `DsotClient` update methods, `updater.svelte.ts`, `UpdateBanner.svelte`, `Settings → Updates`, and Vitest tests | 001 |
| [x] | [003-release-updater-manifest-and-docs.md](./003-release-updater-manifest-and-docs.md) | `scripts/build-updater-manifest.sh`, `.github/workflows/release.yml` required signing key + `.sig` uploads + `publish-updater-manifest` (`latest.json`), and docs updates | 001 |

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

### Task 001 — Signatures have to contain the version
- **Spec said:** `plugins.updater` has a `pubkey` and `endpoints`.
- **Implemented instead:** Also `"requireSignedVersion": true`.
- **Why:** `latest.json` itself is not signed, so a changed one could offer an older release as a new version. The Tauri CLI already signs the version. This can only be turned on without trouble before the first release with updates.
- **Impact on downstream tasks:** Files signed by hand need `tauri signer sign --app-version`.

### Task 001 — Stricter detection of AppImages, and `request_restart()`
- **Spec said:** On Linux, `APPIMAGE` decides if the app can be replaced; restart with `app.restart()`.
- **Implemented instead:** The program must also have been bundled as an AppImage (`bundle_type()`). `app.request_restart()` restarts it.
- **Why:** A `.deb` install that was started by another AppImage inherits `APPIMAGE`, and would overwrite that file. `restart()` blocks a thread of the runtime that closing the app may need.
- **Impact on downstream tasks:** None.

### Task 001 — `tauri-plugin-process` is there but not used
- **Spec said:** Add and register it.
- **Implemented instead:** The same, but nothing calls it: Tauri itself restarts the app, and the interface has no permission for the plugin.
- **Why:** The restart is done in Rust. The plugin can be removed.
- **Impact on downstream tasks:** None.

### Task 003 — `latest.json` also has `windows-x86_64-msi`
- **Spec said:** Three platforms.
- **Implemented instead:** A fourth one for apps installed from the `.msi`, which is signed too. The script requires the three and accepts more; the workflow gives it four.
- **Why:** The `-setup.exe` would install a second copy next to the one from the `.msi`.
- **Impact on downstream tasks:** None.

### Task 003 — More scripts
- **Spec said:** `scripts/build-updater-manifest.sh`.
- **Implemented instead:** Also `write-updater-fragment.sh`, which refuses signatures of another key than the one in `tauri.conf.json`, and `test-updater-manifest.sh`, which CI runs. `upload-release-assets.sh` makes no checksums for `.sig` files. `build-debug.nu desktop --bundle` makes no updates, which would need the key.
- **Why:** With a wrong key, a release would look fine but no app could install it.
- **Impact on downstream tasks:** None.
