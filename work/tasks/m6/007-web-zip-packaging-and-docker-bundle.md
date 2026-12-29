# Task 007: Web Zip Release Packaging (`dsot web install`) & Docker Web Bundle

- **Milestone Index:** [work/tasks/m6/index.md](./index.md)
- **Parent Plan:** [Plan 006: Milestone 6](../../plans/006-milestone-6-web-and-desktop-apps.md)
- **Depends On:** [Task 006](./006-tauri-desktop-app.md)

---

## Objective

Add deterministic release zip packaging (`dsot-web-v<version>.zip` + `.sha256`) to `apps/web`, verify it end-to-end with `dsot web install`, and add a `node:22-slim` build stage to `Dockerfile` so the Docker image bundles the full Svelte Web UI into `/opt/dsot/web` automatically.

---

## Files & Modules in Scope

- `apps/web/scripts/package-zip.mjs` *(new)* & `apps/web/package.json` — `npm run package:zip` builds `dist/` and outputs `apps/web/dist-bundle/dsot-web-v<version>.zip` + `dsot-web-v<version>.zip.sha256` (with `index.html` at zip root and zero parent-traversal paths).
- `Dockerfile` — Add Stage `web-builder` (`node:22-slim`) running `npm ci && npm run build` inside `apps/web`, and copy `/app/apps/web/dist` → `/opt/dsot/web` in the final runtime stage.
- `.dockerignore` — Exclude `apps/web/node_modules`, `apps/web/dist`, `apps/web/dist-bundle`, and `apps/desktop/src-tauri/target`.
- `README.md` — Update documentation to cover building/running `apps/web`, `apps/desktop`, and the all-in-one Docker image (now serving the Web UI out of the box!).

### Explicit Non-Goals

- Do **not** publish images or GitHub Releases automatically yet.

---

## Detailed Requirements

1. **Zip Packaging (`package-zip.mjs`):**
   - Reads version from `apps/web/package.json`.
   - Produces `apps/web/dist-bundle/dsot-web-v<version>.zip` with `index.html` and `assets/*` at the archive root.
   - Computes lowercase hex SHA-256 and writes `<hex>  dsot-web-v<version>.zip\n` to `dsot-web-v<version>.zip.sha256`.
2. **End-to-End Verification with `dsot web install`:**
   - Run `dsot --data-dir <tmp> web install --file apps/web/dist-bundle/dsot-web-v*.zip --sha256 <hex>` and verify `<tmp>/web/index.html` is extracted cleanly and `dsot --data-dir <tmp> web status` reports installed!
3. **Docker Multi-Stage Update:**
   - `Dockerfile` has 3 clean stages: `rust-builder`, `web-builder`, and minimal `runtime` (`debian:bookworm-slim` non-root `dsot` user) copying both `/usr/local/bin/dsot` and `/opt/dsot/web`.

---

## Acceptance Criteria

- [ ] `npm --prefix apps/web run package:zip` produces `dsot-web-v<version>.zip` and `.sha256` cleanly.
- [ ] `dsot web install --file ... --sha256 ...` installs the real Svelte bundle cleanly into a temp `--data-dir`.
- [ ] `Dockerfile` cleanly integrates `web-builder` → `/opt/dsot/web` and `.dockerignore` excludes `node_modules`.
- [ ] `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` pass cleanly.

---

## Verification

```bash
npm --prefix apps/web run check
npm --prefix apps/web run test
npm --prefix apps/web run package:zip
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```
