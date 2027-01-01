# Self-Hosted Server & Docker

Running DSOT on a home server, NAS, or VPS gives you:

- An **always-on Iroh peer** so your laptop and phone can sync even when they are never online at the same time.
- A **Web interface** accessible from any browser on your LAN (or over HTTPS behind a reverse proxy).
- A **REST API** (`/api/v1/*`) for scripts and automation.

## Quick Start with Docker / Podman

Multi-arch images (`linux/amd64` and `linux/arm64`) are published to GitHub Container Registry at `ghcr.io/davidblkx/dsot` with both `dsot serve` and the Web UI pre-installed.

Create a `docker-compose.yml`:

```yaml
services:
  dsot:
    image: ghcr.io/davidblkx/dsot:latest
    restart: unless-stopped
    hostname: dsot
    ports:
      - "8080:8080"
    volumes:
      # Writable by UID 1000 (the container's `dsot` user)
      - ./data:/data
      # Your existing music library, mounted read-only
      - ${MUSIC_DIR:-./music}:/music:ro
    environment:
      # Optional: omit to choose a password on first visit in the Web UI
      DSOT_HTTP_PASSWORD: ${DSOT_HTTP_PASSWORD:-}
      # Optional: free token from https://www.discogs.com/settings/developers
      # If empty, the one that your devices share is used
      DSOT_DISCOGS_TOKEN: ${DSOT_DISCOGS_TOKEN:-}
```

Start the container:

```bash
mkdir -p data
MUSIC_DIR=~/Music docker compose up -d
```

Open `http://<server-ip>:8080` in your browser.

## First-Run Password Setup

- If `DSOT_HTTP_PASSWORD` is **not** set, DSOT starts in **Setup Mode**: all `/api/v1/*` data endpoints stay locked (`401`), and the first visitor to the Web UI chooses the server password (minimum 8 characters).
- Once a password is created, Setup Mode is permanently disabled (`409 Conflict`).
- If you want headless provisioning, set `DSOT_HTTP_PASSWORD` before starting the container. (It only sets a password when none exists yet—it will not overwrite a password changed later.)

> **Security note:** Passwords (Argon2id hashes) and API tokens (BLAKE3 hashes) are stored in `/data/http_auth.json` (`0600`), completely outside `dsot.db` and never synced to other devices.

## Adding Your Mounted Music Folder

The Docker image sets `XDG_CONFIG_HOME=/data/config`, so configuration changes persist across container updates in `./data/config/dsot/config.toml`.

To index your mounted `/music` folder, either add a local volume in the Web UI under **Settings → Storage**, or add this to `./data/config/dsot/config.toml`:

```toml
[storage.local.music]
path = "/music"
mode = "read_only"
```

Then click **Scan** in the Web UI (or run `docker compose exec dsot dsot file scan`).

## Exposing Over the Internet (Reverse Proxy + HTTPS)

DSOT's built-in HTTP server does not terminate TLS. Put a reverse proxy such as **Caddy**, **Nginx**, or **Traefik** in front of port `8080` and enable `secure_cookies`:

```toml
[http]
secure_cookies = true
```

Or via environment variable: `DSOT_HTTP_SECURE_COOKIES=true`.

Example Caddyfile:

```caddyfile
music.example.com {
    reverse_proxy 127.0.0.1:8080
}
```

## Pairing Devices with Your Docker Server

Generate a one-time pairing ticket from the Web UI under **Devices → Create pairing ticket**, or via CLI:

```bash
docker compose exec dsot dsot device invite
```
