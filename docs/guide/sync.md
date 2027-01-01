# Pairing & Syncing Devices

DSOT syncs your music catalog directly between your devices over **Iroh** (QUIC + mutual cryptographic device identity). You never need a cloud account.

Your devices form one **network** that shares one library. The connections stay peer-to-peer, but you only have to pair a new device with *one* device of the network: the others learn about it by themselves.

## Joining a Network

Pairing links a device into a library using a one-time ticket (`dsot1...`).

> **Important:** The device that *enters* the ticket gets the library of the device that *made* it. Libraries are never merged. Make the ticket on the device whose library you want to keep.

### From the CLI

1. On **Device A** (the device with your library):
   ```bash
   dsot device invite
   # Or, if Device A is already running as a server:
   dsot serve --invite
   ```
   This prints a one-time `dsot1...` ticket and waits for the other device.

2. On **Device B** (the new device):
   ```bash
   dsot device pair dsot1...
   ```

### From Desktop, Web, or Android

- On **Device A:** Open **Devices → Create pairing ticket** and copy/share the ticket.
- On **Device B:** Open **Devices → Join a network**, paste the ticket, and tap **Join network**.

### Replacing an Existing Library

If Device B already has a library, DSOT tells you what would be lost (artists, releases, recordings, …) and changes nothing. The ticket stays valid, so you can go on with the same one:

- **Desktop, Web, Android:** confirm with **Replace and join**.
- **CLI:** repeat the command with `--replace`:
  ```bash
  dsot device pair dsot1... --replace
  ```

The library is only replaced after Device A has accepted the ticket. **Audio files on disk are never deleted** by joining or syncing. Afterwards, scan your volumes so that files the new library knows are linked again; what is left over can be [cleaned up](./storage.md#cleaning-up-dangling-files).

## Syncing Changes

### Automatically

While DSOT is open (Desktop, Android, or `dsot serve`), it syncs with the network by itself:

| Setting in `[network]` | Default | Meaning |
| --- | --- | --- |
| `auto_sync_on_start` | `true` | Sync when DSOT goes online |
| `auto_sync_interval_secs` | `900` | Sync regularly, every 15 minutes (`0` = never) |
| `auto_sync_debounce_secs` | `10` | Sync once nothing changed on this device for 10 seconds (`0` = not after changes) |

Changes to [queues](./playback.md#fast-syncing) only wait for half a second. You find these settings under **Settings → Network** as well. Changes to them are used without a restart. On Android, nothing runs while the app is closed. Other CLI commands do not sync in the background either.

### On Demand

Run `dsot sync`, or tap **Sync network** in Desktop, Web, or Android. DSOT starts with the device that was seen last and then tries all others. To sync with a single device, use `dsot sync <DEVICE_NAME>`.

- **Always-on peer:** Keep `dsot serve` (or Docker) running on a home server/NAS so any device can sync whenever it comes online.
- **Offline edits:** Edit artists, albums, or inbox items offline on any device. When devices reconnect, DSOT uses a cell-level LWW-CRDT with Hybrid Logical Clocks and Merkle diffing to exchange only the changed fields and converge deterministically.

The **Activity** button shows [running syncs](./artists-and-activity.md#activity), and lets you cancel them.

## Synced Settings

Settings about your library as a whole are synced as well. In the apps, these tabs or sections say **Synced across devices**:

- **Playback:** which [queues](./playback.md#which-queues-are-kept) are kept
- **Catalogs:** their order, whether Deezer and Discogs are used, the Discogs token, and the MusicBrainz contact and server
- **GitHub:** the token, repository, labels, and server for reporting issues

Change one of them anywhere, and your other devices use it after the next sync, without a restart. If two devices change the same setting, the last change wins.

Everything about a single device stays there, in its `config.toml`: its name, logging, network, storages (also S3 buckets and their keys), and the HTTP server. Passwords and API tokens of the HTTP server are never synced either.

A device uses the first value it finds: `DSOT_*` environment variable → synced setting → `config.toml` → default. See [Synced Settings](../reference/configuration.md#synced-settings) in the configuration reference for all keys and the CLI commands.

> **Tokens:** The Discogs and GitHub tokens only go to your own paired devices, over end-to-end encrypted connections. A device that you remove keeps the tokens it already has: if you lost it, revoke them at Discogs and GitHub.

When a device joins a network without replacing its library, settings you already changed on it are kept if they are newer than those of the network.

## Managing Paired Devices

```bash
dsot device info              # show this device's name and EndpointId
dsot device list              # list paired devices
dsot device remove <TARGET>   # revoke a device's access
```

## Relays & LAN-Only Mode

By default, Iroh tries direct peer-to-peer connections first and falls back to Iroh's public encrypted relays if NAT traversal requires it (all traffic remains end-to-end encrypted with your device keys).

- **LAN-only (zero external contact):** Set `network.relay_enabled = false` in `config.toml`. You can pass `--addr <IP:PORT>` to `dsot sync` if needed. Without relays, devices cannot look up each other's addresses: two devices that were never connected to each other do not sync directly, but through a device both know, so changes can take until the next regular sync to arrive.
- **Self-hosted relays:** Set `network.relay_urls = ["https://relay.example.com"]` in `config.toml`.
