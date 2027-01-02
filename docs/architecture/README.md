# Architecture Overview

DSOT is built around a single UI-agnostic Rust core (`dsot-core`) backed by one SQLite database (`dsot.db`). Every client—CLI, HTTP server/Web, Tauri Desktop, and Android/Android Auto—is a thin adapter over the same `dsot_core::app::App` facade.

## Documents in This Section

- **[Data Model & SQLite Schema](./data-model.md)** — Every synced and device-local table in `dsot.db`, entity relationships, FTS5 indexes, enums, and sync invariants.
- **[Backend Capabilities (`App` Facade)](./backend-capabilities.md)** — Complete catalog of operations, workflows, background tasks, error kinds, and platform-specific adapters available to any UI.
- **[Architecture Decision Records](../adr/README.md)** — Context and trade-offs behind each major architectural decision (ADR 001–010).

---

## Core Architectural Invariants

1. **Single-SQLite ACID storage:** Sync cells, projected domain tables, FTS5 search indexes, and device-local file/cache metadata all live in `<data_dir>/dsot.db`. No second embedded database is used.
2. **Cell-level LWW-CRDT sync:** Every synced table is a projection of `sync_cells` keyed by `(table_name, row_id, col_name)` with Hybrid Logical Clock (`hlc`) timestamps and a Merkle tree (`sync_merkle`) for fast diffing. References between tables are **soft** (no SQL foreign keys) because sync batches may arrive in any order.
3. **Internal UUIDv7 IDs vs. external anchors:** Every entity uses an internal `EntityId` (time-ordered UUIDv7). External IDs (`Mbid`, `deezer:*`, `discogs:*`, `musicbrainz:*`) are optional and stored alongside internal IDs so local-only music, bootlegs, and catalog changes never break references.
4. **Peer-first networking:** Devices pair via one-time tickets (`dsot1...`) and sync directly over encrypted Iroh QUIC connections (falling back to relays only for NAT traversal). Audio files transfer on demand via content-addressed `iroh-blobs`.
5. **Strict local vs. synced boundary:** Device paths, volume mounts, S3 credentials, HTTP auth (`http_auth.json`), and device identity keys (`device.key`) never enter `sync_cells`. Only catalog data, asset/location metadata, playlists, queues, inbox items, paired devices, and opted-in `library_settings` sync.
6. **UI-agnostic core:** `dsot-core` never depends on any UI or HTTP framework. All UI-facing operations go through `dsot_core::app::App`, taking and returning plain serializable structs.

---

## Workspace & Runtime Containers

```mermaid
flowchart TD
    subgraph Clients["Client Interfaces (Thin Adapters)"]
        CLI["dsot-cli (CLI commands)"]
        HTTP["dsot-cli (HTTP /api/v1 + Static Web)"]
        WEB["Web SPA (Svelte 5 / TypeScript)"]
        DESK["Desktop App (Tauri v2 IPC + Local Audio)"]
        AND["Android App & Android Auto (Kotlin / Compose / ExoPlayer)"]
    end

    subgraph Bridges["Language & Transport Bridges"]
        FFI["dsot-ffi (UniFFI Kotlin bindings)"]
    end

    subgraph Core["dsot-core (crates/core)"]
        APP["App Facade (app::App)"]
        STORE["DsotStore + LibraryService (SQLite + CRDT + FTS5)"]
        FILES["Files & Storage (Local, Cache, S3, Importer, Mirror, Organizer)"]
        CAT["Catalog Chain (Deezer, MusicBrainz, Discogs)"]
        NET["Iroh Network (P2P Sync, Pairing, iroh-blobs)"]
        PLAY["Audio Engine (symphonia + cpal, optional feature)"]
    end

    subgraph External["Local Files & External Services"]
        DB[("dsot.db (SQLite)")]
        CFG["config.toml / device.key / http_auth.json"]
        VOL["Local Volumes, USB Drives, S3 Buckets"]
        PEERS["Paired DSOT Devices (Iroh QUIC)"]
        APIS["Deezer / MusicBrainz / Discogs / GitHub APIs"]
    end

    CLI --> APP
    HTTP --> APP
    WEB -->|HTTP /api/v1| HTTP
    DESK --> APP
    AND --> FFI --> APP

    APP --> STORE --> DB
    APP --> FILES --> VOL
    APP --> CAT --> APIS
    APP --> NET --> PEERS
    APP --> PLAY
    APP --> CFG
```

### Crate & App Responsibilities

| Path | Package | Role |
| --- | --- | --- |
| `crates/core` | `dsot-core` | Domain models, SQLite storage & migrations, cell-level CRDT sync, Iroh P2P networking & blobs, multi-backend file storage, auto-importer/organizer/tagger, multi-provider catalog chain, playback engine (`audio` feature), GitHub issue client, and the `App` facade. |
| `crates/music_brainz` | `music_brainz` | Standalone, rate-limited (1 req/sec) MusicBrainz HTTP API client with retry/backoff and required `User-Agent`. |
| `crates/ffi` | `dsot-ffi` | UniFFI bindings exposing `App` (with a Tokio runtime and FFI-safe records) to Kotlin on Android. |
| `apps/cli` | `dsot-cli` (`dsot`) | Command-line interface, local audio playback (`dsot play`), static Web UI installer/server, and `/api/v1` REST API with Argon2id + Bearer token auth. |
| `apps/desktop` | `dsot-desktop` | Tauri v2 shell embedding `App` directly in-process, with native audio playback queue worker, OS folder pickers, updater, and optional Remote Server window mode. |
| `apps/web` | Web SPA | Browser UI talking either to `/api/v1` (Web/Docker/Remote) or Tauri IPC (Desktop). |
| `apps/android` | Android app | Native Kotlin + Jetpack Compose app embedding `dsot-core` via `dsot-ffi`, ExoPlayer playback, SAF folder import, and Media3 `MediaLibraryService` for Android Auto. |

---

## Data Directory Layout (`<data_dir>`)

Only one DSOT process may hold a data directory at a time (enforced via an exclusive advisory lock file):

| File / Folder | Synced? | Purpose |
| --- | :---: | --- |
| `dsot.db` (+ `-wal`, `-shm`) | Partially | SQLite database containing synced tables (`sync_cells` + projections) and device-local tables (`local_files`, `file_pins`, `local_volumes`, `meta`). |
| `device.key` | No | Ed25519 Iroh device identity key (`0600`). |
| `http_auth.json` | No | Argon2id password hash and BLAKE3 API token hashes (`0600`, HTTP server only). |
| `cache/` | No | Local LRU download cache for audio files fetched from peers or S3. |
| `web/` | No | Installed static Web UI bundle (managed by `dsot web install`). |
| `music/` | No | Fallback path for the built-in `default` managed volume when no OS music directory exists. |

Configuration lives separately in `<config_dir>/dsot/config.toml` (device-local, never synced).
