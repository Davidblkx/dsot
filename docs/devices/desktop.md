# Desktop App (Linux, macOS, Windows)

The DSOT Desktop app wraps the Svelte interface in a lightweight Tauri v2 window with **DSOT running directly inside the app**—no separate background server is needed.

## Download & Install

Grab the installer for your OS from the [GitHub Releases](https://github.com/Davidblkx/dsot/releases) page:

| Platform | Files | Notes |
| --- | --- | --- |
| **Linux (`x86_64`)** | `dsot-desktop-vX.Y.Z-linux-x86_64.deb`, `.AppImage` | Built on Ubuntu 24.04 (requires glibc 2.39+: Debian 13, Ubuntu 24.04+, Fedora 40+). |
| **macOS (Apple Silicon)** | `dsot-desktop-vX.Y.Z-macos-aarch64.dmg` | Drag `DSOT.app` to Applications. Intel Macs are not supported. |
| **Windows (`x86_64`)** | `dsot-desktop-vX.Y.Z-windows-x86_64.msi`, `*-setup.exe` | Standard MSI or NSIS installer. |

Verify any download with its matching `.sha256` file:

```bash
sha256sum --check dsot-desktop-v0.1.0-linux-x86_64.AppImage.sha256
```

### First-Launch OS Security Prompts

If a release is built without paid Apple/Windows signing certificates:
- **macOS:** The app uses an ad-hoc signature. On first launch, allow it under **System Settings → Privacy & Security → Open Anyway**.
- **Windows:** SmartScreen may warn on unsigned installers—click **More info → Run anyway** after verifying the `.sha256` checksum.

## Automatic Updates

When it starts, the app asks GitHub for the newest release and shows a banner if there is a new version. Without a connection, nothing happens. Versions up to 0.2.0 cannot do this: download the next one by hand.

| Installed from | What the banner offers |
| --- | --- |
| Linux `.AppImage`, macOS, Windows | **Update & Restart** downloads the new version, checks its signature, installs it and starts it. |
| Linux `.deb` | **Download from GitHub** opens the page of the release, where you get the new package. |

- Dismissing the banner hides it until there is another version.
- **Settings → Updates** shows the release notes, checks again when you ask, and can turn off the check at the start.
- An AppImage replaces its own file, so keep it in a folder that you can write to.
- For a while after a release is published, its files are still being built. Checking then says that there is no update for this computer yet.

## Local Mode vs. Remote Server Mode

- **Local mode (default):** DSOT opens your local library and `config.toml` directly in-process, with native OS folder pickers for importing music and adding local storage volumes.
- **Remote server mode:** Open **Settings → Server** and enter the URL of a self-hosted `dsot serve --http` instance (such as your NAS or Docker container). It opens in a dedicated window talking over HTTP without needing local database access.

## Running Alongside the CLI (`dsot serve`)

The Desktop app shares the same default data directory and `config.toml` as the `dsot` CLI. Because DSOT holds an exclusive lock on its data directory while running:

- Stop `dsot serve` before opening the Desktop app against the same library, **or**
- Keep `dsot serve --http` running and connect to it from Desktop's **Remote Server** mode (or your web browser).

If the library is locked when the Desktop app opens, it displays a recoverable message with a **Retry** button rather than crashing.
