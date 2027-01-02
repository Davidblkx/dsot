# Architecture Decision Records (ADRs)

ADRs record consequential architectural decisions made on `next_gen`, their context, alternatives considered, and trade-offs.

## Naming & Format

Use zero-padded sequential filenames: `NNN-short-kebab-title.md` (e.g., `001-single-sqlite-sync.md`).

Each ADR should include:
1. **Status** (`Proposed`, `Accepted`, `Superseded by NNN`)
2. **Context** — what problem or constraint forces a decision
3. **Decision** — what we chose and why
4. **Consequences** — trade-offs, invariants, and what this rules out

## Index

- [ADR 001: Single-SQLite Storage, Cell-Level LWW Sync, and Schema Evolution](./001-sync-and-schema-evolution.md)
- [ADR 002: Layered, Resilient Device Configuration (`bakunin_config`)](./002-configuration.md)
- [ADR 003: Library-First Hybrid Runtime, Node Modes, and Iroh Relays](./003-runtime-and-node-topology.md)
- [ADR 004: Digital Audio Files, Storage Volumes, Health/Priority Resolution, and Pluggable Backends](./004-digital-files-and-storage-backends.md)
- [ADR 005: Automatic Album Import, Structured File Organization, and Opt-In Tag Writing](./005-local-file-import-organization-and-tagging.md)
- [ADR 006: Multi-Provider Catalog Orchestration (Deezer, Discogs, MusicBrainz) and Synced External IDs](./006-multi-provider-catalog-and-external-ids.md)
- [ADR 007: Multi-Binary Architecture (CLI/HTTP Server, Svelte Web, Tauri Desktop, Android/UniFFI, and Docker)](./007-multi-binary-architecture-http-api-and-auth.md)
- [ADR 008: Audio Playback Architecture](./008-audio-playback.md)
- [ADR 009: Album-First Library Model, Virtual Editions, and Composers](./009-album-first-library-model.md)
- [ADR 010: First-Party Persistent Queues, Playlists, and Fast Queue Sync](./010-queues-and-playlists.md)
- [ADR 011: Content-Addressed Artwork Storage, P2P Sync, and Multi-Provider Acquisition](./011-artwork-storage-sync-and-providers.md)
