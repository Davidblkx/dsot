# Welcome to DSOT

**DSOT** is a local-first, peer-to-peer music library manager and collector's catalog built in Rust.

It lets you organize your artists, albums, tracks, and digital audio files across all of your devices—**Desktop (Linux, macOS, Windows)**, **Android & Android Auto**, **Self-Hosted Server / Docker**, **Web UI**, and **CLI**—without surrendering your library to a central cloud service.

## What DSOT Does Today

- **Full offline music catalog on every device:** Artists, aliases, composers, albums & editions (including virtual editions), recordings, tracks, playlists, persistent queues, and an Inbox for unsorted items—stored in a single SQLite database with instant full-text search (FTS5).
- **Peer-to-peer device sync (Iroh):** Pair your laptop, phone, and home server with a one-time ticket (`dsot1...`). Metadata syncs automatically with conflict resolution; audio files transfer on demand via content-addressed `iroh-blobs`.
- **Flexible storage volumes:** Index local folders, removable USB drives / MP3 players (with `dsot storage remap` when drive letters or mount points change), and S3-compatible buckets (AWS S3, Backblaze B2, Cloudflare R2, MinIO).
- **Automatic album import & organization:** Point DSOT at a downloads folder to group albums, match them against **Deezer**, **MusicBrainz**, and **Discogs** in fallback order, organize filenames with custom templates, and optionally write tags back to local files (protecting cloud copies with `no_metadata`).
- **Apps for every device:**
  - **Desktop app** (Linux, macOS Apple Silicon, Windows) with DSOT built in—no server required.
  - **Native Android app** with adaptive two-pane layouts for foldables (such as Samsung Z Fold) and tablets, plus **Android Auto** browsing, search and playback.
  - **Self-hosted Server & Docker** exposing a Web UI and `/api/v1` REST API with local Argon2id password authentication and Bearer API tokens.

> **Note on playback:** DSOT [plays your music](./guide/playback.md) on every device, with playlists and with queues that you can continue on another one. Files are downloaded completely before they play.

## Where to Start

- Want to understand the model first? Read [How DSOT Works](./guide/how-it-works.md).
- Ready to install? Pick your device:
  - [Desktop App](./devices/desktop.md)
  - [Android & Android Auto](./devices/android.md)
  - [Self-Hosted Server & Docker](./devices/server-and-docker.md)
  - [CLI & Web Interface](./devices/cli-and-web.md)
- Looking up a flag or setting? Jump to the [CLI Command Reference](./reference/cli.md) or [Configuration Reference](./reference/configuration.md).
