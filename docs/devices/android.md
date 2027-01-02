# Android & Android Auto

The DSOT Android app is a native Kotlin + Jetpack Compose application with **DSOT (`dsot-core`) embedded directly on the phone** via UniFFI. Your entire library metadata is stored locally in SQLite and syncs peer-to-peer with your other devices over Iroh.

## Download & Install

1. Download `dsot-vX.Y.Z-android.apk` (includes `arm64-v8a` and `armeabi-v7a`) from [GitHub Releases](https://github.com/Davidblkx/dsot/releases).
2. Verify the checksum against `dsot-vX.Y.Z-android.apk.sha256` if desired.
3. Open the `.apk` on your Android device (Android 8.0 / API 26 or newer) and allow installation from your browser or file manager.

> **Tip:** Release builds are signed with a persistent release key so future versions update in place without losing data. Debug builds use a different signature and cannot overwrite a release install.

### Updates

**Settings → Updates → Check for updates** asks GitHub for the newest release. If there is one, you see its notes and a button that opens its page, where you download the `.apk`. The app does not look by itself and installs nothing.

## Foldable & Tablet Layout (Samsung Z Fold)

DSOT adapts automatically to your screen size and hinge posture:

- **Folded / Phone screen (Compact):** Bottom navigation bar and single-pane views for one-handed use.
- **Unfolded Z Fold / Tablet (≥ 600 dp):** Switches to a left Navigation Rail and a side-by-side **List–Detail** two-pane layout (Artists + Artist details, Inbox + Resolution, Storage + Controls) while avoiding the fold/hinge crease. Your selected item stays open as you fold and unfold.

The button next to the search switches the library between a **list** and **cards**. The tabs below choose between **Artists**, **Albums**, **Composers**, and **Playlists**; see [Albums, Editions & Composers](../guide/albums-and-composers.md) and [Playing Music](../guide/playback.md#playlists). Wide screens get more columns.

## Importing Music Folders on Android

Because Android restricts direct filesystem access to shared folders:

1. Go to **Storage → Import folder** and pick a folder using the system folder picker.
2. DSOT copies the selected audio files into its app-managed music storage, matches albums against your configured catalog providers (Deezer, MusicBrainz, Discogs), and adds them to your library.
3. Albums that cannot be matched automatically appear in the **Inbox** with suggested releases so you can resolve them in one tap.

## Pairing with Your Other Devices

> **Important:** Your phone gets the library of the device that made the ticket. If there is a library on the phone already, DSOT shows what would be lost and asks before replacing it. Audio files are kept.

1. On your Desktop or Server, generate a one-time pairing ticket (**Devices → Create pairing ticket**, or `dsot device invite` / `dsot serve --invite`).
2. On Android, open **Devices → Join a network**, paste the `dsot1...` ticket, and tap **Join network**.
3. The phone now syncs by itself while the app is open. Tap **Sync network** to sync at once. See [Pairing & Syncing Devices](../guide/sync.md).

## Logs & Troubleshooting on Android

Under **Settings → Device & Logging**, you can enable file logging (`<filesDir>/logs/dsot.log`), inspect recent log lines inside the app, clear the log, or share it via Android's Share Sheet. The shared file provider is strictly restricted to the `logs/` folder and can never expose your database or device keys.

## Android Auto

DSOT registers a Media3 `MediaLibraryService` so your car head unit can **browse Artists and Albums, run full-text Search, and play tracks, Playlists and Queues** directly from your local DSOT library.

- Albums open their [default edition](../guide/albums-and-composers.md#the-default-edition). Without one, each edition is listed.
- Only DSOT itself, Android Auto, Android Automotive, and trusted system media controllers are allowed to connect.
- Choosing a track plays its album from there on. A playlist or a saved queue, also one of another device, plays with one touch. Tracks without an audio file are not listed. See [Playing Music](../guide/playback.md).
- "Play … on DSOT" by voice is not supported yet.

### Testing with the Android Auto Desktop Head Unit (DHU)

1. Install DSOT on your phone.
2. Open Android Auto settings on the phone, enable **Developer mode**, turn on **Unknown sources**, and start the **Head unit server**.
3. Connect the phone over USB and run:

```bash
adb forward tcp:5277 tcp:5277
desktop-head-unit
```
