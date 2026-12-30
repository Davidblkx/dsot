# Pairing & Syncing Devices

DSOT syncs your music catalog directly between your devices over **Iroh** (QUIC + mutual cryptographic device identity). You never need a cloud account.

## Pairing Two Devices

Pairing links a new device into your existing library using a one-time ticket (`dsot1...`).

> **Important:** The device *joining* a library must have an empty local library. If you already added items on both devices, DSOT refuses to merge two distinct libraries.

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

- On **Device A:** Open **Devices → Generate Pairing Ticket** and copy/share the ticket.
- On **Device B:** Open **Devices → Pair Device**, paste the ticket, and confirm.

## Syncing Changes

Once paired:

- **On demand:** Run `dsot sync` (syncs with all reachable paired devices) or `dsot sync <DEVICE_NAME>` (or tap **Sync Now** in Desktop, Web, or Android).
- **Always-on peer:** Keep `dsot serve` (or Docker) running on a home server/NAS so any device can sync whenever it comes online.
- **Offline edits:** Edit artists, albums, or inbox items offline on any device. When devices reconnect, DSOT uses a cell-level LWW-CRDT with Hybrid Logical Clocks and Merkle diffing to exchange only the changed fields and converge deterministically.

## Managing Paired Devices

```bash
dsot device info              # show this device's name and EndpointId
dsot device list              # list paired devices
dsot device remove <TARGET>   # revoke a device's access
```

## Relays & LAN-Only Mode

By default, Iroh tries direct peer-to-peer connections first and falls back to Iroh's public encrypted relays if NAT traversal requires it (all traffic remains end-to-end encrypted with your device keys).

- **LAN-only (zero external contact):** Set `network.relay_enabled = false` in `config.toml`. You can pass `--addr <IP:PORT>` to `dsot sync` if needed.
- **Self-hosted relays:** Set `network.relay_urls = ["https://relay.example.com"]` in `config.toml`.
