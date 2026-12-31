# Storage Volumes & Cloud Backends

Audio files live in **named storage volumes** configured locally on each device in `config.toml` (or via **Settings → Storage** in the Web, Desktop, and Android apps).

## Built-In `default` Volume & Download Cache

Every DSOT device automatically starts with:

- **`default` (priority `10`, `managed`):** A `dsot` folder inside your OS music directory (or `<data_dir>/music` if none is configured).
- **`cache` (priority `20`):** A local download cache for files fetched or pinned from peers or cloud storage, bounded by `storage.cache_max_bytes` (default 10 GiB).

## Adding Local Folders & External Drives

Volumes you add under `[storage.local.<name>]` are **`read_only` by default** so DSOT never modifies or deletes your existing files unless you opt in with `mode = "managed"`.

```toml
[storage.local.nas]
path = "/mnt/nas/music"
priority = 10
mode = "read_only"

[storage.local.dap]
path = "/mnt/usb-player/Music"
priority = 15
mode = "managed"
layout = "{album_artist}/{year} - {album}/{disc_prefix}{track:02} - {title}.{ext}"
advertise_to_peers = false
```

### Checking Volume Health

```bash
dsot storage status
```

Shows every configured volume, paired peers, and S3 bucket in ascending priority order along with its health (`healthy`, `degraded`, `offline`). Unplugged USB drives or unreachable S3 buckets are safely skipped.

### Remapping a Moved Drive (`dsot storage remap`)

If an external drive gets a new drive letter on Windows (`D:\` → `Z:\`) or a new mount point on Linux/macOS, remap it without re-indexing:

```bash
dsot storage remap dap /mnt/new-mount-point
```

DSOT checks the volume marker file so you cannot accidentally remap to the wrong drive, and updates `config.toml` atomically while preserving your comments. *(Stop `dsot serve` before running `dsot storage remap`.)*

## S3-Compatible Cloud Storage

Configure any S3-compatible bucket (AWS S3, Backblaze B2, Cloudflare R2, MinIO) under `[storage.s3.<name>]`:

```toml
[storage.s3.cloud]
bucket = "my-music-archive"
region = "us-east-1"
endpoint = "https://s3.us-west-004.backblazeb2.com"
prefix = "audio/"
priority = 100
mode = "managed"
path_style = false
no_metadata = true
```

Provide credentials via environment variables (recommended, keeps secrets out of `config.toml`):

```bash
export DSOT_S3_CLOUD_ACCESS_KEY_ID="..."
export DSOT_S3_CLOUD_SECRET_ACCESS_KEY="..."
```

*(Replace `CLOUD` with your uppercase backend name.)*

### Protecting Cloud Hashes with `no_metadata`

Writing tags into an audio file changes its bytes and BLAKE3 hash. S3 volumes default to `no_metadata = true` (and you can enable it on any local volume too) so `dsot file write-tags` skips any asset that has a copy on a `no_metadata` storage.

## Fetching, Pinning & Copying Files

```bash
dsot file scan                           # index local volumes (never modifies files)
dsot file list                           # list indexed audio assets
dsot file show <ASSET_ID>                # show asset metadata and all known locations
dsot file fetch <ASSET_ID>               # download from best available peer or S3
dsot file pin <ASSET_ID>                 # keep in local cache across prunes
dsot file unpin <ASSET_ID>               # allow cache eviction again
dsot file cache status                   # inspect cache size and pinned count
dsot file cache prune                    # evict unpinned files down to cache_max_bytes
dsot file upload <ASSET_ID> cloud        # copy a single asset to a managed volume/bucket
dsot file sync-to dap --pinned           # bulk-copy pinned (or --artist / --release) assets
dsot file remove-copy <ASSET_ID> dap     # remove a copy from a managed volume/bucket
```

## Automatic NAS / Archive Mirroring

Turn on `auto_mirror` for a storage that should hold **a copy of every audio file in your library**, such as a NAS folder or an S3 bucket. The device it belongs to then fetches whatever is missing by itself, for as long as `dsot serve` or an app is running there.

```toml
[storage]
mirror_max_concurrent = 1            # files at the same time (1 to 8)
mirror_max_bytes_per_sec = 5000000   # for all of them together; 0 for no limit

[storage.local.nas]
path = "/srv/music"
mode = "managed"
auto_mirror = true
```

The same settings are under **Settings → Storage** in the apps. They apply right away, without a restart. Only `managed` storages can be mirrored to: on a `read_only` storage, `auto_mirror` is ignored with a warning.

**When it runs:** after every [sync](./sync.md) with another device, after the regular and debounced automatic syncs of this device, and when you change the storage settings. If all automatic syncs are turned off, it only runs when another device syncs with this one or when you start it.

**What it does:**

- The latest files come first, so a new album is copied before the rest of a long backlog.
- Each file comes from the best available source: another local volume, the download cache, a paired device, or an S3 bucket.
- A device that is offline or drops the connection is left alone until the next run. Files that something else has are still copied, and the rest follows once the device is back.
- Every file is verified with its BLAKE3 hash before it is placed according to the `layout` of the volume. Incomplete downloads are deleted and start over.
- Downloads pass through the cache, so there has to be room for the files in transit. They do not stay there, unless they are pinned.
- If a storage refuses three files in one run, for example because the disk is full, the run ends for that storage and the reason is shown.

**Watching and starting it:** the **Storage** view shows whether a run is active, how many files were copied, how many are pending, and which devices could not be reached. **Mirror now** starts a run, and [Activity](./artists-and-activity.md#activity) shows its progress and can cancel it. From the command line:

```bash
dsot storage status                  # also shows how many files are pending
dsot storage mirror                  # fill all storages with auto_mirror, once
dsot storage mirror --volume dap     # fill any managed storage, once
```

*(Like other commands, `dsot storage mirror` needs the data directory for itself. While `dsot serve` is running, use the web interface or the [HTTP API](../reference/http-api.md) instead.)*

**Good to know:**

- The speed limit applies to downloads and to uploads to S3 on the device that mirrors. Copies between folders of the same device are not slowed down.
- Mirroring only adds files. Deleting something from the library does not delete it from the mirror; such files can be [cleaned up](#cleaning-up-dangling-files).
- Writing tags changes a file, so the mirror fetches the new version **and keeps the old one next to it**. The old one is listed as dangling until the next scan of the mirror, which adds it to the library as a separate file. Tag your files before you turn on mirroring, or set `no_metadata = true` where the originals are.
- Pending only counts files that a configured storage or a paired device is known to have.

## Cleaning Up Dangling Files

A *dangling* file is an audio file in a `managed` local volume that is not in your library, such as one left behind when the device [joined another network](./sync.md#replacing-an-existing-library).

1. **Scan first** (`dsot file scan`, or **Storage → Scan**). Files that were never scanned are not in the library yet, so they count as dangling too.
2. **Look at the list:**
   ```bash
   dsot file dangling                 # all managed local volumes
   dsot file dangling --volume dap    # only one of them
   ```
   Or use **Settings → Storage → Check for dangling files** (on Android, **Settings → Dangling files**).
3. **Delete them**, which cannot be undone:
   ```bash
   dsot file dangling --delete
   ```
   The apps ask for a confirmation first.

`read_only` volumes and S3 buckets are never checked, and a file that the library knows by the time you confirm is kept.
