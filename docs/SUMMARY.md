# Summary

[Introduction](./intro.md)
- [How DSOT Works](./guide/how-it-works.md)

# Setup by Device

- [Desktop App (Linux, macOS, Windows)](./devices/desktop.md)
- [Android & Android Auto](./devices/android.md)
- [Self-Hosted Server & Docker](./devices/server-and-docker.md)
- [CLI & Web Interface](./devices/cli-and-web.md)

# User Guides

- [Pairing & Syncing Devices](./guide/sync.md)
- [Storage Volumes & Cloud Backends](./guide/storage.md)
- [Importing, Organizing & Tagging Music](./guide/importing-and-organizing.md)
- [Albums, Editions & Composers](./guide/albums-and-composers.md)
- [Playing Music](./guide/playback.md)
- [Catalog Providers & Inbox Triage](./guide/catalogs-and-inbox.md)
- [Cleaning Up Artists & Watching Activity](./guide/artists-and-activity.md)

# Reference

- [CLI Command Reference](./reference/cli.md)
- [Configuration Reference](./reference/configuration.md)
- [HTTP API & Authentication](./reference/http-api.md)

# Architecture & Developers

- [Building from Source & Debug Builds](./dev/building.md)
- [Creating a Release](./create-release.md)
- [Architecture Overview](./architecture/README.md)
  - [Data Model & SQLite Schema](./architecture/data-model.md)
  - [Backend Capabilities (`App` Facade)](./architecture/backend-capabilities.md)
- [Architecture Decision Records](./adr/README.md)
  - [ADR 001: Single-SQLite Storage & Sync](./adr/001-sync-and-schema-evolution.md)
  - [ADR 002: Layered Resilient Configuration](./adr/002-configuration.md)
  - [ADR 003: Hybrid Runtime & Iroh Relays](./adr/003-runtime-and-node-topology.md)
  - [ADR 004: Digital Audio Files & Storage Backends](./adr/004-digital-files-and-storage-backends.md)
  - [ADR 005: Auto-Import, Organization & Tag Writing](./adr/005-local-file-import-organization-and-tagging.md)
  - [ADR 006: Multi-Provider Catalogs & External IDs](./adr/006-multi-provider-catalog-and-external-ids.md)
  - [ADR 007: Multi-Binary Architecture & HTTP Auth](./adr/007-multi-binary-architecture-http-api-and-auth.md)
  - [ADR 008: Audio Playback Architecture](./adr/008-audio-playback.md)
  - [ADR 009: Album-First Library Model](./adr/009-album-first-library-model.md)
  - [ADR 010: Persistent Queues & Playlists](./adr/010-queues-and-playlists.md)
