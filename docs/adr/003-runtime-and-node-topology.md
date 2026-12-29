# ADR 003: Library-First Hybrid Runtime, Node Modes, and Iroh Relays

- **Status:** Accepted
- **Date:** 2026-12-29

## Context

DSOT must run across very different personal devices:
- **Mobile & Android Auto:** Must embed `dsot-core` directly in-process for offline playback and native OS media integration (`MediaLibraryService`); cannot depend on a separate local background daemon.
- **Headless Home Server / NAS / Cheap VPS:** Runs always-on with no GUI or audio output to provide high-availability metadata sync and `iroh-blobs` media hosting.
- **Speaker Appliance (e.g., Raspberry Pi + speaker):** Runs headless with audio output enabled, controlled remotely from a phone or desktop (Spotify Connect / MPD style).
- **Desktop & CLI:** Should work standalone out of the box with zero daemon setup, while also supporting an optional local background daemon (`dsot serve`) or remote control of another node.

Additionally, while Iroh's default public relays (`n0.computer`) work well for development and lightweight metadata sync, they are shared and rate-limited and are not intended for sustained production audio streaming when mobile carrier CGNAT prevents direct UDP hole-punching.

## Decision

### 1. Library-First Hybrid Runtime (Embedded + Optional Daemon)

All domain, storage, sync, file, and network capabilities live inside `dsot-core` as an embeddable library:

- **Embedded mode (default for CLI, Mobile, Android Auto, standalone Desktop):** The process loads `dsot-core` directly, owns the `data_dir` lock, opens SQLite, and (optionally) binds an Iroh `Endpoint`.
- **Daemon / Node mode (`dsot serve`):** The exact same `dsot-core` library runs as a long-lived headless process for NAS/home-server sync+blob hosting and speaker appliances (e.g., Raspberry Pi).
- **Single-owner `data_dir` lock:** Only one live process may own a `data_dir` (its `device.key`, `HlcClock`, and Iroh `Endpoint`) at a time, guarded by a lockfile inside `data_dir`. In later milestones, when `dsot serve` owns `data_dir`, local CLI/UI clients can communicate with it over a local Unix socket (`dsot.sock`) using the same command API that remote clients use over Iroh (`/dsot/control/1`).

### 2. Service-Oriented Core Boundary

Expose high-level operations in `dsot-core` through typed service methods (e.g., `LibraryService`, and in future milestones `PlayerService`) rather than leaking raw SQLite transactions into frontends. This keeps `dsot-core`:
- Directly callable from `dsot-cli` and future FFI/mobile shells.
- Trivial to expose later over local IPC (`dsot.sock`) or remote Iroh control streams (`/dsot/control/1`) for remote speaker control.

### 3. Configurable Iroh Relays (`network.relay_urls`)

- `network.relay_urls` in `config.toml` defaults to empty, which selects `iroh::RelayMode::Default` (public relays—sufficient for development and Milestone 1 metadata sync).
- When one or more relay URLs are configured, `dsot-core::network` uses `iroh::RelayMode::Custom(...)`, allowing a self-hosted `iroh-relay` on a low-cost VPS (1 vCPU, 512 MB–1 GB RAM, 1 TB+ egress) to handle unthrottled fallback streaming without code changes.

## Consequences

### Positive
- Zero setup friction for standalone CLI/mobile/Android Auto apps.
- Natural path to headless NAS nodes and Raspberry Pi speaker appliances controlled from mobile over Iroh without duplicating business logic.
- Prevents two local processes from corrupting HLC monotonicity or fighting over the same Iroh `Endpoint` / `device.key`.
- Seamless transition from free public Iroh relays to a self-hosted `iroh-relay` via one config field.

### Negative / Trade-offs
- Requires maintaining a `data_dir` lockfile (and later local IPC forwarding when a daemon is active on the same machine).
- Remote speaker control requires defining a `/dsot/control/1` protocol in Milestone 3 (kept clean by structuring `dsot-core` around service interfaces now).
