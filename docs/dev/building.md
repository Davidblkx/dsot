# Building from Source & Debug Builds

This page is for developers and contributors building DSOT locally.

## Prerequisites

- **Core & CLI:** Rust toolchain (2024 edition). On Linux, also `pkg-config` and the ALSA headers for `dsot play` and the desktop app:
  ```bash
  sudo apt install pkg-config libasound2-dev      # Debian, Ubuntu
  sudo dnf install pkgconf-pkg-config alsa-lib-devel   # Fedora
  ```
  Without them, build the CLI with `cargo build -p dsot-cli --no-default-features`, as the Docker image does. `dsot-core` only has the audio engine with its `audio` feature.
- **Web UI (`apps/web`):** Node.js 22+
- **Desktop (`apps/desktop`):** Node.js 22+ and [Tauri v2 system prerequisites](https://v2.tauri.app/start/prerequisites/)
- **Android (`apps/android`):** JDK 17+, Android SDK (platform 36), Android NDK 28+, `cargo-ndk`, and Android Rust targets:
  ```bash
  rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
  cargo install cargo-ndk
  ```

## Quick Local Debug Builds (Nushell)

With [Nushell](https://www.nushell.sh), `scripts/build-debug.nu` builds debug binaries for any or all targets and prints their paths:

```bash
nu scripts/build-debug.nu cli
nu scripts/build-debug.nu web                               # also builds dist-bundle/dsot-web-v*.zip
nu scripts/build-debug.nu desktop                           # pass --bundle to build OS installers too
nu scripts/build-debug.nu android --install                 # installs arm64-v8a debug APK via adb
nu scripts/build-debug.nu android --abis x86_64 --install   # for an x86_64 emulator
nu scripts/build-debug.nu all
```

## Running Tests & Lints

```bash
# Rust workspace (dsot-core, dsot-cli, dsot-ffi, music_brainz)
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo check -p dsot-cli --no-default-features   # without audio, like Docker
cargo test --workspace

# Web UI (Svelte 5 + TypeScript + Vitest)
cd apps/web && npm ci && npm run check && npm run test && npm run build

# Desktop Tauri backend (kept outside root Cargo workspace)
cargo clippy --locked --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml

# Android (unit tests & lint — needs no device or NDK)
cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug
```

## Shared Design Tokens

Colors, typography, spacing, and breakpoints live in `docs/design/tokens.json`. After editing it, regenerate the Web/Desktop CSS variables:

```bash
npm --prefix apps/web run tokens
```

## Building This Documentation Site Locally

Install [mdBook](https://rust-lang.github.io/mdBook/) and run:

```bash
mdbook serve docs --open    # live reload at http://localhost:3000
mdbook build docs           # outputs static HTML to target/book/
```
