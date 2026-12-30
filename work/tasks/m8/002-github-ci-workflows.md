# Task 002: GitHub CI Workflows (`ci.yml` & `android-ci.yml`)

- **Milestone Index:** [work/tasks/m8/index.md](./index.md)
- **Parent Plan:** [Plan 008: Milestone 8](../../plans/008-milestone-8-ci-and-release-pipelines.md)

---

## Objective

Create `.github/workflows/ci.yml` (Rust workspace, Web UI, Desktop Tauri) and `.github/workflows/android-ci.yml` (Android unit tests & lint) running on pull requests and pushes to `main` and `next_gen`.

---

## Files & Modules in Scope

- `.github/workflows/ci.yml` *(new)*
- `.github/workflows/android-ci.yml` *(new)*

### Explicit Non-Goals

- Do **not** write release or Docker publish workflows yet (Task 003).

---

## Detailed Requirements

### 1. `.github/workflows/ci.yml`

- Triggers: `push` on `branches: [main, next_gen]`, and `pull_request`.
- `permissions: contents: read`, `concurrency: { group: ci-${{ github.ref }}, cancel-in-progress: true }`.
- **Job `rust` (`ubuntu-latest`):**
  - `dtolnay/rust-toolchain@stable` with `components: rustfmt, clippy` + `Swatinem/rust-cache@v2`.
  - `cargo fmt --all --check`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo test --workspace`
- **Job `web` (`ubuntu-latest`, `working-directory: apps/web`):**
  - `actions/setup-node@v4` (Node 22, `cache: npm`, `cache-dependency-path: apps/web/package-lock.json`).
  - `npm ci`, `npm run check`, `npm run test`, `npm run build`.
- **Job `desktop` (`ubuntu-latest`):**
  - Installs Linux WebKitGTK / Tauri system packages (`libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`, `libssl-dev`, `pkg-config`).
  - Builds `apps/web` (`npm ci && npm run build`) so `frontendDist` exists for `tauri::generate_context!()`.
  - Runs `cargo clippy --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings` and `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml`.

### 2. `.github/workflows/android-ci.yml`

- Triggers on `push` (`[main, next_gen]`) and `pull_request` with `paths` covering `apps/android/**`, `crates/ffi/**`, `crates/core/**`, `scripts/build-android-ffi.sh`, `Cargo.toml`, `Cargo.lock`, `.github/workflows/android-ci.yml`.
- `permissions: contents: read`, `concurrency: { group: android-ci-${{ github.ref }}, cancel-in-progress: true }`.
- Sets up Rust (`dtolnay/rust-toolchain@stable` + `Swatinem/rust-cache@v2`), JDK 17 (`actions/setup-java@v4`, `temurin`), and `gradle/actions/setup-gradle@v4`.
- Runs `./gradlew :app:testDebugUnitTest :app:lintDebug` inside `apps/android`.
- Uploads `apps/android/app/build/reports/` and `apps/android/app/build/test-results/` on failure (`if: failure()`).

---

## Acceptance Criteria

- [x] Both workflow YAML files parse cleanly with valid GitHub Actions syntax (verified via `python3 -c 'import yaml; ...'` and `actionlint` if installed).
- [x] All CI commands match the exact commands verified locally in the repo.

---

## Verification

```bash
python3 -c 'import yaml, glob; [yaml.safe_load(open(p)) for p in glob.glob(".github/workflows/*.yml")]; print("YAML OK")'
```
