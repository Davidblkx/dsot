# Task 004: Web, Desktop & Android Mirror UI + Documentation

- **Milestone Index:** [work/tasks/m13/index.md](./index.md)
- **Parent Plan:** [Plan 013: Milestone 13](../../plans/013-milestone-13-auto-mirroring-storage.md)
- **Depends On:** [Task 003](./003-cli-http-desktop-and-ffi-mirror.md)

---

## Objective

Add **Mirror Status + "Mirror Now"** and **Settings → Storage** `auto_mirror` / concurrency / bandwidth controls to **Web & Desktop (`apps/web`)** and **Android (`apps/android`)**, with unit tests, and update user/reference documentation (`docs/`).

---

## Files & Modules in Scope

- `apps/web/src/lib/client/{types,index,http,tauri}.ts` & `apps/web/src/lib/config/patch.ts` — Add `MirrorStatus`, `MirrorReport`, `mirrorStatus()`, `mirrorNow(volume?)`, and `auto_mirror` / `mirror_max_concurrent` / `mirror_max_bytes_per_sec` in `ConfigPatch`.
- `apps/web/src/routes/StorageView.svelte` — Show Mirror status panel (enabled volumes, active/idle, completed/pending counts, offline peers, **"Mirror Now"** button, periodic status refresh while active) and `auto_mirror` badge on volume cards.
- `apps/web/src/components/settings/Volumes.svelte` — Add `auto_mirror` toggle (enabled only when `mode === "managed"`) on local & S3 volumes, plus `mirror_max_concurrent` and bandwidth limit (`MB/s`, `0` = unlimited).
- `apps/web/tests/` — Extend `storage-devices.test.ts`, `settings.test.ts`, `patch.test.ts`, and `fakes.ts`.
- `apps/android/app/src/main/java/pt/davidpires/dsot/` — Wire `mirrorStatus` / `mirrorNow` in `DsotBackend` & `DsotRepository`, show Mirror status + **"Mirror Now"** in `StorageScreen` / `StorageViewModel`, add `auto_mirror` + mirror tuning in `SettingsSections` / `ConfigPatchBuilder`, and add JVM unit tests.
- `docs/guide/storage.md` & `docs/reference/{cli,configuration,http-api}.md` — Document automatic NAS/archive mirroring, `auto_mirror`, throttling settings, `dsot storage mirror`, and `/api/v1/storage/mirror*`.

### Explicit Non-Goals

- Do **not** allow toggling `auto_mirror = true` on a `read_only` volume in the UI (disable the checkbox with a brief hint).

---

## Acceptance Criteria

- [ ] Web & Desktop Storage view displays live mirror status and triggers `mirrorNow`; Settings edits `auto_mirror`, `mirror_max_concurrent`, and `mirror_max_bytes_per_sec` cleanly via `ConfigPatch`.
- [ ] Android Storage & Settings unit tests pass cleanly (`./gradlew :app:testDebugUnitTest :app:lintDebug`).
- [ ] `npm --prefix apps/web run check && npm --prefix apps/web run test && npm --prefix apps/web run build` and `cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml` pass cleanly.
- [ ] Zero broken Markdown links across `docs/`.

---

## Verification

```bash
npm --prefix apps/web run check
npm --prefix apps/web run test
npm --prefix apps/web run build
cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings
```
