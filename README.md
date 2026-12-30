# DSOT

**DSOT** is a local-first, peer-to-peer music library manager, collector's catalog, and player built in Rust.

## North Star

The long-term goal of DSOT is to replace fragmented music apps—**YouTube Music** (listening, streaming, playlists, offline caching, Android Auto), **Discogs** (tracking owned physical media and editions), and **Bandsintown** (following artists and live events)—with a single system that you own and control across all of your devices.

DSOT is built for people who buy physical media, maintain their own digital music libraries, and want full library visibility on every device without surrendering their data to a central service.

---

## Guiding Principles

Every design and implementation choice in DSOT should uphold these invariants:

1. **Local-First & Offline-Capable**
   Every device holds the full library metadata locally and remains fully usable offline. Networking enhances the experience through synchronization and on-demand streaming; it is never a prerequisite.

2. **Single-Owner, Multi-Device First**
   Optimize first for one person's library synchronized across their own devices (paired via Iroh cryptographic keys). Keep data boundaries clean enough that multi-user support or selective sharing can be layered later without rewriting the core.

3. **Single-SQLite Source of Truth (with Schema Evolution Built In)**
   Domain tables, SQLite FTS5 search indexes, and the append-only synchronization operation log live inside a **single SQLite database** so every write commits data, search indexes, and sync history in one atomic ACID transaction (no dual-database write hazards). Sync is designed from day one for:
   - Causal ordering resilient to cross-device clock skew (e.g., Hybrid Logical Clocks)
   - Forward-compatible schema evolution (self-describing, versioned operations—never fragile positional binary blobs)
   - Log compaction and snapshotting so sync cost stays bounded over years of use
   - Transport independence (sync protocol logic decoupled from networking)

4. **Peer-First Networking (Iroh + Optional Home Node + Cloud Backends)**
   Devices connect directly over QUIC via **Iroh** with cryptographic peer identity (`EndpointId`) and use **`iroh-blobs`** for verified, content-addressed media transfer and streaming. An optional always-on headless DSOT node (NAS/home server) acts as an always-available peer, while pluggable storage backends (**S3**, **Google Drive**, local filesystem) allow digital audio files to live anywhere.

5. **Split Metadata and Digital Files (3-Layer Model)**
   Metadata is tiny and replicated to every device; audio binaries are large and distributed selectively. To support offline caching, multiple encodings, and multi-backend storage, DSOT separates:
   - **`Recording`** — the musical work/recording (metadata synced everywhere)
   - **`AudioAsset`** — a specific encoded audio file (BLAKE3 content hash, codec, bitrate, duration, size)
   - **`FileLocation`** — where an asset resides (local path on a device, a peer via `iroh-blobs`, an S3 key, or a Google Drive file ID)

6. **MusicBrainz as Catalog Anchor, Not Primary Key**
   MusicBrainz provides the core discography model (`Artist → ReleaseGroup → Release → Recording → Track`) and a deterministic global cross-reference. However, DSOT entities always use internal **UUIDv7** primary keys (`EntityId`) with optional external identifiers (`Mbid`, and later Discogs/event IDs) so unmatched files, bootlegs, personal physical copies (grading, purchase info, shelf location), and upstream MBID merges never break internal references.

7. **UI-Agnostic Rust Core, CLI First, Simplicity Over Magic**
   All domain logic, storage, sync, and networking live in `dsot-core` with zero UI framework coupling—making it straightforward to drive a fast CLI today (`dsot-cli`), desktop/mobile UIs tomorrow, and thin native platform shells (such as Kotlin/Media3 for **Android Auto** via FFI) later. Prefer explicit, readable Rust over heavy proc-macros and excessive crate splitting.

---

## Roadmap

### Milestone 1 — Library Organization & Core Sync Engine (Current Focus)
- Core domain model for library organization (`Artist`, `ReleaseGroup`, `Release`, `Recording`, `Track`, `InboxItem`) with MusicBrainz lookup/enrichment
- Single-SQLite persistence with FTS5 search and atomic sync operation log
- Sync engine with causal ordering, deterministic replay, and explicit schema-evolution rules
- Iroh device pairing and metadata sync between two `dsot-cli` nodes

### Milestone 2 — Digital Files & Multi-Backend Storage
- Local audio scanning, tag extraction, and BLAKE3 fingerprinting (`AudioAsset` + `FileLocation`)
- Peer-to-peer file transfer via `iroh-blobs`
- Pluggable storage backends (local disk, optional headless home node, S3, Google Drive) and offline pin management

### Milestone 3 — Playback, Streaming & Playlists
- Synced playlists and playback queue management
- Local playback and on-demand streaming from peers or cloud storage
- Offline cache eviction and format preference (e.g., FLAC on desktop/NAS, Opus on mobile)

### Milestone 4 — Collector & Ecosystem Features
- Physical media collection tracking (owned copies, wishlist, condition/grading, purchase notes, shelf location—Discogs replacement)
- Artist event/concert tracking (Bandsintown replacement)
- Graphical desktop/mobile clients and native **Android Auto** integration backed by `dsot-core`

---

## Repository Structure

```text
.
├── Cargo.toml                  # Cargo workspace root
├── README.md                   # Project North Star (this file)
├── AGENTS.md                   # Engineering & workflow instructions for AI agents
├── crates/
│   ├── core/                   # dsot-core: domain model, storage, sync, network, files
│   ├── ffi/                    # dsot-ffi: dsot-core for Kotlin, used by the Android app
│   └── music_brainz/           # Standalone, rate-limited MusicBrainz API client
├── apps/
│   ├── cli/                    # dsot-cli (`dsot` binary): primary client, dev driver & HTTP server
│   ├── android/                # Android app (Kotlin, Compose), with Android Auto
│   ├── web/                    # Web interface (Svelte), also used by the desktop app
│   └── desktop/                # Desktop app (Tauri), not part of the Cargo workspace
├── docs/
│   ├── adr/                    # Architecture Decision Records
│   ├── architecture/           # Lightweight C4 docs (L1, L2, L3)
│   └── design/                 # Design tokens shared by all apps
├── scripts/                    # Builds crates/ffi for Android
└── work/
    ├── thoughts/               # Raw ideas and explorations
    ├── plans/                  # Full feature designs ready to split into tasks
    └── tasks/                  # Scoped, self-contained tasks for execution
```

---

## Getting Started

### Prerequisites
- Rust toolchain (2024 edition)

### Build, Test & Run

```bash
# Build the workspace
cargo build

# Run all unit and integration tests
cargo test

# Run the CLI
cargo run -p dsot-cli -- info
```

### Using the CLI

```bash
dsot init --name desktop                 # create the database and device key
dsot artist add "Pink Floyd"
dsot mb search release "The Wall"        # find an MBID, then:
dsot mb import release <MBID>
dsot search wall

dsot device invite                       # prints a one-time ticket
dsot device pair <TICKET>                # on the other device
dsot sync                                # sync with all paired devices that are online
dsot serve                               # stay online for the others
```

Audio files live in named storages. A managed `default` music folder exists from the start; add others under `[storage.local.<name>]` and `[storage.s3.<name>]` in the configuration. Volumes you add are read-only unless you set `mode = "managed"`.

```bash
dsot storage status                      # every storage and whether it is usable
dsot storage remap usb /mnt/usb          # a drive moved; nothing is indexed again
dsot file scan                           # index local volumes, never modifying files
dsot file list
dsot file fetch <ASSET_ID>               # from the best available device or bucket
dsot file pin <ASSET_ID>                 # keep it available offline
dsot file sync-to player --pinned        # copy to a managed volume or bucket
dsot file cache prune

dsot file import ~/Downloads --dry-run   # match folders of albums to releases of online catalogs
dsot file import ~/Downloads             # copy them into the default volume (or --move)
dsot inbox list                          # albums without a certain match; then:
dsot file import <DIR> --release-id discogs:249504   # or --as-is to trust the tags
dsot file organize --dry-run             # rename files after the library and the layout
dsot file write-tags --volume default    # write the library's metadata into the files
```

Tags are only written when you ask for it. Set `no_metadata = true` on a storage to protect its files from that; it is the default for S3 storages.

Add `--json` to any command for scripting, and run `dsot config init` for a commented configuration file.

Albums are looked up on Deezer, then MusicBrainz, then Discogs, until one matches; change the order with `catalog.providers`. Discogs needs a free [personal access token](https://www.discogs.com/settings/developers) in `DSOT_DISCOGS_TOKEN` and is skipped without one.

```bash
dsot catalog providers                   # which catalogs are used, and why not
dsot catalog search "Trust" --artist Low --provider deezer
dsot catalog import deezer:302127        # add a release without having files
```

### Server, HTTP API & Docker

`dsot serve --http` also offers a REST API under `/api/v1` and a web interface, by default only on `http://127.0.0.1:8080`. Change that with `--bind` or in the `[http]` section of the configuration.

```bash
dsot serve --http --bind 0.0.0.0:8080
dsot http set-password                   # or set DSOT_HTTP_PASSWORD, or let the first visitor choose one
dsot http token create backup            # for scripts: Authorization: Bearer <TOKEN>
dsot http token list
dsot http token revoke backup
dsot web install --file web.zip          # the web interface, see below; or --url
```

Until a password or token is set, whoever opens the web interface first chooses the password, so do that before others can reach the server. `http.auth_required = false` turns the login off and then only works on this device, unless you pass `--allow-insecure-no-auth`. There is no TLS: put a reverse proxy in front of it to use it over the internet, and set `http.secure_cookies = true`.

With Docker or Podman, the image includes the web interface, and everything but the music is kept in `./data`:

```bash
MUSIC_DIR=~/Music docker compose up -d
```

Add the mounted folder to `data/config/dsot/config.toml` (or under Settings → Storage in the web interface) to index it:

```toml
[storage.local.music]
path = "/music"
```

### Web Interface & Desktop App

Both are the same interface, in `apps/web`. It needs Node.js 22 or later.

```bash
cd apps/web && npm ci
npm run dev                              # http://localhost:5173, using `dsot serve --http`
npm run check && npm run test
npm run package:zip                      # dist-bundle/dsot-web-v<version>.zip and .sha256
dsot web install --file dist-bundle/dsot-web-v0.1.0.zip
```

Without `--file` or `--url`, `dsot web install` downloads the interface of the [release](https://github.com/Davidblkx/dsot/releases) with the version of `dsot`, once there is one.

The desktop app has DSOT built in and does not need a server. It uses the same configuration and library as `dsot`, so only one of them can run at a time. Settings → Server opens the interface of another server. Building it needs the [prerequisites of Tauri](https://v2.tauri.app/start/prerequisites/).

```bash
cd apps/desktop && npm ci
npm run dev
npm run build                            # installers in src-tauri/target/release/bundle
```

Colors, spacing and so on are defined in `docs/design/tokens.json`; run `npm run tokens` in `apps/web` after changing them.

### Android App

The app has DSOT built in as well, through `crates/ffi`. It has two panes on foldables and tablets. Building it needs JDK 17 or later, the Android SDK with platform 36 and NDK 28 or later, and:

```bash
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo install cargo-ndk
cd apps/android
./gradlew :app:testDebugUnitTest         # needs no device and no NDK
./gradlew :app:installDebug              # -Pdsot.abis=arm64-v8a builds only one ABI, -Pdsot.profile=release optimizes it
./gradlew :app:connectedDebugAndroidTest # with the native library, on a device
```

Gradle runs `scripts/build-android-ffi.sh` for the native library and its Kotlin code. Set `ANDROID_HOME`, or `sdk.dir` in `apps/android/local.properties`.

Android only lets the app use folders of its own. Storage → Import folder copies music from a folder that you choose. A device can only join a library while its own is empty.

**Android Auto** can browse artists and albums and search, but DSOT cannot play music yet. To try it with the [Desktop Head Unit](https://developer.android.com/training/cars/testing/dhu): install the app on a phone, turn on *Unknown sources* in the developer settings of Android Auto, choose *Start head unit server* there, then run `adb forward tcp:5277 tcp:5277` and `desktop-head-unit`.

### Debug Builds & Releases

With [Nushell](https://www.nushell.sh), one script makes debug builds of everything and prints where they are:

```bash
nu scripts/build-debug.nu cli            # or web, desktop, android, all
nu scripts/build-debug.nu android --install
```

Releases are built by GitHub Actions when a GitHub Release is published; never push tags by hand. [docs/create-release.md](./docs/create-release.md) explains how to make one and how to set up signing.

### MusicBrainz Examples

```bash
cargo run -p music_brainz --example artist_search
```
