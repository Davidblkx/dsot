# CLI & Web Interface

The `dsot` binary is both a full command-line client for power users/scripts and a self-hosted HTTP + Web UI server (`dsot serve --http`).

## Installing the `dsot` Binary

Download the archive for your platform from [GitHub Releases](https://github.com/Davidblkx/dsot/releases):

- **Linux (`x86_64`):** `dsot-vX.Y.Z-linux-x86_64.tar.gz`
- **Linux (`aarch64` / ARM64):** `dsot-vX.Y.Z-linux-aarch64.tar.gz`
- **macOS (Apple Silicon):** `dsot-vX.Y.Z-macos-aarch64.tar.gz`
- **Windows (`x86_64`):** `dsot-vX.Y.Z-windows-x86_64.zip`

Extract `dsot` into a directory on your `PATH` (for example `/usr/local/bin` or `~/.local/bin`) and verify:

```bash
dsot info
```

## Initializing Your Device

```bash
dsot init --name laptop         # creates data directory, device key, SQLite DB, and config.toml
dsot config check               # verifies your configuration has zero errors
```

By default, DSOT stores its database and config in your OS's standard data/config directories. Pass `--data-dir <PATH>` or `--config <PATH>` to override them, and add `--json` to any command for machine-readable output.

## Installing the Static Web Interface

The Web UI is distributed separately as `dsot-web-vX.Y.Z.zip` so the CLI binary stays small. Install it with one command:

```bash
# Downloads and verifies the matching release zip + .sha256 automatically
dsot web install

# Or install from a local zip file
dsot web install --file dsot-web-v0.1.0.zip --sha256 <HEX>

# Check installation status
dsot web status
```

`dsot web install` verifies the SHA-256 checksum, rejects unsafe zip paths (zip-slip / symlinks / zip bombs), refuses to overwrite non-DSOT directories, and swaps the bundle atomically into `<data_dir>/web/`.

## Starting the HTTP Server & Web UI

```bash
# Local-only on http://127.0.0.1:8080
dsot serve --http

# Reachable on your LAN
dsot serve --http --bind 0.0.0.0:8080
```

### Managing Passwords & API Tokens

```bash
# Set (or replace) the Web UI password (invalidates all existing browser sessions)
dsot http set-password

# Create a Bearer token for scripts (`Authorization: Bearer dsot_tok_...`)
dsot http token create backup
dsot http token list
dsot http token revoke backup
```

### Disabling Auth on Localhost Only

If you only access DSOT from the same machine (`127.0.0.1` / `::1`), you can set `http.auth_required = false` in `config.toml`. DSOT still enforces `Host` and `Origin` checks to prevent CSRF and DNS rebinding from other browser tabs.

Binding a non-loopback address (`0.0.0.0`) with `http.auth_required = false` is refused unless you explicitly pass `--allow-insecure-no-auth`.
