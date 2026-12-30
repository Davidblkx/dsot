# Task 003: Signed Updater Artifacts, `latest.json` Release Job & Docs

- **Milestone Index:** [work/tasks/m11/index.md](./index.md)
- **Parent Plan:** [Plan 011: Milestone 11](../../plans/011-milestone-11-desktop-auto-updates.md)
- **Depends On:** [Task 001](./001-tauri-updater-plugin-and-commands.md)

---

## Objective

Update `.github/workflows/release.yml` to **require** `TAURI_SIGNING_PRIVATE_KEY`, upload signed updater bundles + `.sig` files for Linux (`.AppImage`), macOS (`aarch64` `.app.tar.gz`), and Windows (`-setup.exe`), assemble and attach a verified Tauri v2 `latest.json` manifest via a testable `scripts/build-updater-manifest.sh` helper, and update `docs/create-release.md` and `docs/devices/desktop.md`.

---

## Files & Modules in Scope

- `scripts/build-updater-manifest.sh` *(new, executable `chmod +x`)* — Pure bash/python/jq script taking `TAG`, `NOTES` (or `--notes-file`), `PUB_DATE`, and 3 platform fragment JSON files (`linux-x86_64`, `darwin-aarch64`, `windows-x86_64`) and emitting a valid Tauri v2 `latest.json` (plus failing if any expected platform or signature is missing/empty!).
- `.github/workflows/release.yml` —
  - In `desktop` job:
    - Fail fast if `TAURI_SIGNING_PRIVATE_KEY` secret is missing (pointing to `docs/create-release.md`).
    - Pass `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` to `npm --prefix apps/desktop run build`.
    - Collect & upload updater bundles + `.sig` files alongside existing installers:
      - Linux: `dsot-desktop-$TAG-linux-x86_64.AppImage` + `.AppImage.sig`
      - macOS: `dsot-desktop-$TAG-macos-aarch64.app.tar.gz` + `.app.tar.gz.sig`
      - Windows: `dsot-desktop-$TAG-windows-x86_64-setup.exe` + `-setup.exe.sig`
    - Write a small JSON fragment (`updater-$PLATFORM.json` with `platform`, `url`, `signature`) and upload it via `actions/upload-artifact@v7`.
  - Add **`publish-updater-manifest`** job (`needs: [verify-version, desktop]`, `runs-on: ubuntu-latest`):
    - Downloads the 3 `updater-*.json` artifacts.
    - Reads release notes & `publishedAt` via `gh release view "$TAG" --json body,publishedAt`.
    - Runs `scripts/build-updater-manifest.sh` to generate `latest.json`.
    - Uploads `latest.json` to the release via `gh release upload "$TAG" latest.json --clobber` (note: do NOT upload `latest.json.sha256` if not needed, or keep `latest.json` directly at release root as Tauri expects).
- `docs/create-release.md` — Document required `TAURI_SIGNING_PRIVATE_KEY` & `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` setup (with backup warning), update Release Matrix with `latest.json` and `.app.tar.gz` / `.sig` assets.
- `docs/devices/desktop.md` — Document automatic updates (macOS, Windows, Linux `.AppImage`) and `.deb` notification fallback.

### Explicit Non-Goals

- Do **not** trigger releases on raw tag pushes (`push: tags:`) — keep `release: types: [published]` + `workflow_dispatch`.
- Do **not** add Intel macOS (`darwin-x86_64`) to `latest.json`.

---

## Detailed Requirements

1. **`latest.json` Schema (Tauri v2):**
   ```json
   {
     "version": "0.2.0",
     "notes": "...",
     "pub_date": "2026-12-30T15:00:00Z",
     "platforms": {
       "linux-x86_64": {
         "signature": "<contents of .AppImage.sig>",
         "url": "https://github.com/Davidblkx/dsot/releases/download/v0.2.0/dsot-desktop-v0.2.0-linux-x86_64.AppImage"
       },
       "darwin-aarch64": {
         "signature": "<contents of .app.tar.gz.sig>",
         "url": "https://github.com/Davidblkx/dsot/releases/download/v0.2.0/dsot-desktop-v0.2.0-macos-aarch64.app.tar.gz"
       },
       "windows-x86_64": {
         "signature": "<contents of -setup.exe.sig>",
         "url": "https://github.com/Davidblkx/dsot/releases/download/v0.2.0/dsot-desktop-v0.2.0-windows-x86_64-setup.exe"
       }
     }
   }
   ```
   - Note: `version` is SemVer (`0.2.0`, without leading `v`, or Tauri accepts both—use `0.2.0` cleanly).
   - Verify exact Tauri v2 artifact paths produced by `createUpdaterArtifacts: true` on Linux/macOS/Windows (`bundle/appimage/*.AppImage.sig`, `bundle/macos/*.app.tar.gz` + `.sig`, `bundle/nsis/*-setup.exe.sig`)!
2. **Local Verification of `scripts/build-updater-manifest.sh`:**
   - Test locally with 3 mock fragment files and verify the generated `latest.json` parses cleanly and contains all 3 platforms + signatures.

---

## Acceptance Criteria

- [x] `scripts/build-updater-manifest.sh` is executable, validates inputs, and produces a valid Tauri v2 `latest.json` in a local test run.
- [x] `.github/workflows/release.yml` requires `TAURI_SIGNING_PRIVATE_KEY`, uploads `.app.tar.gz` + `.sig` files, and runs `publish-updater-manifest` after `desktop`.
- [x] `docs/create-release.md` and `docs/devices/desktop.md` are updated and have zero broken Markdown links.

---

## Verification

```bash
# Test manifest builder locally with mock fragments
# Validate docs Markdown links & workspace checks:
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```
