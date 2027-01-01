# How DSOT Works

DSOT is designed around a few core ideas that keep your library fast, private, and resilient across all of your devices.

## 1. Local-First, Peer-to-Peer

Every DSOT device keeps a complete copy of your **library metadata** in a single local SQLite database (`dsot.db`). You can browse, search, edit, and organize your catalog completely offline.

When two paired devices come online, they connect directly over encrypted QUIC using **Iroh** (using relays only when needed to traverse NATs) and exchange only the exact fields that changed since the last sync.

- **No mandatory central server:** You can pair just a laptop and a phone directly.
- **Optional home node:** Running `dsot serve` on a NAS, Raspberry Pi, or Docker host gives you an always-on peer so your devices can sync even when they are never online at the same time.

## 2. Metadata vs. Audio Files (The 3-Layer Model)

Metadata is tiny (megabytes for tens of thousands of tracks), while lossless audio files are large (hundreds of gigabytes). DSOT keeps them separate:

1. **Catalog metadata (`Artist` → `ReleaseGroup` → `Release` → `Recording` → `Track`):** Replicated to every paired device.
2. **`AudioAsset`:** A specific encoded audio file identified by its **BLAKE3 content hash**, codec, bitrate, duration, and size.
3. **`FileLocation`:** Every place where that asset currently exists—a local folder, an external USB drive, a paired device over `iroh-blobs`, or an S3 bucket.

Because audio files are tracked by content hash, DSOT can move, copy, cache, or remap a drive without duplicating or losing track of your music.

A `ReleaseGroup` is what the apps call an [album](./albums-and-composers.md), and each `Release` of it is an edition. Several tracks can point to the same `Recording`, so a virtual edition plays the files of another one.

## 3. Storage Priorities & Health

Every device resolves audio files in **ascending priority order**:

| Default Priority | Source | Example |
| :---: | --- | --- |
| `10` | Local volumes | Built-in `default` music folder, external USB drives |
| `20` | Local download cache | Files fetched or pinned from peers/cloud |
| `50` | Paired devices | Your desktop or home server via `iroh-blobs` |
| `100` | Cloud storage | S3-compatible buckets (B2, R2, MinIO, AWS S3) |

Every storage source reports its health (`healthy`, `degraded`, `offline`). If a USB drive is unplugged or you have no internet connection for S3, DSOT simply skips it and tries the next available source.

## 4. Internal IDs + Multi-Provider Catalogs

Every artist, album, and track gets its own internal UUIDv7 ID. External IDs from **Deezer**, **MusicBrainz**, and **Discogs** are stored alongside it rather than acting as the primary key. That means:

- Local-only recordings, bootlegs, and personal editions work without needing an online match.
- You can match albums using whichever catalog provider knows them best.
- Changing or merging upstream IDs never breaks your local library.

## 5. Device-Local Configuration & Security

- Your `config.toml` is **never synced**—every device has its own paths, mounted drives, log level, and HTTP settings.
- Settings about the library as a whole, such as the catalogs and their tokens, are [shared by your devices](./sync.md#synced-settings) instead. They are part of `dsot.db`, which only your user account can read.
- HTTP passwords (Argon2id hashes) and API tokens (BLAKE3 hashes) live strictly in a local `<data_dir>/http_auth.json` file (`0600`), completely outside `dsot.db` and never synced.
