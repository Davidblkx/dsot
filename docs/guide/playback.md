# Playing Music

DSOT plays your music on every device, one track after the other. What you play is a [queue](#queues), which is saved and can be continued on another device. [Playlists](#playlists) are lists of tracks that you keep.

| Where | How |
| --- | --- |
| **Desktop app** | Press **Play album** on a release, **Play** next to one of its tracks to start there, **Play playlist**, or **Play** next to a recording or a search result. The sound comes from the app itself. |
| **Web interface** | The same buttons. The browser plays, and gets the file from the server. |
| **Android** | **Play album**, **Play** next to a track of an album, **Play playlist**, or **Play** next to a recording that you searched for. |
| **Android Auto** | Choose a track under **Artists** or **Albums**, or search for it. Everything under **Playlists** and **Queues** plays as a whole. |
| **CLI** | `dsot play --release <ID>`, `--playlist <ID>`, or `--queue <ID>`. `dsot play <ID>` plays just one recording or audio file, without a queue. |

Tracks without a **Play** button have no audio file in your library.

## The Player

While there is a track, the player stays at the bottom of every page. It has previous and next, play and pause, stop (which also closes it), loop, a button that opens the queue, and a slider to go to another position. On the desktop and in the web interface, it also has the volume, which is remembered on that device. On Android, use the volume keys.

On Android, music goes on in the background. You can control it from the notification, the lock screen, a headset or the car, including previous and next. It pauses when you unplug your headphones and for phone calls.

On the page of a recording, the desktop app and the web interface can also play one specific file. That does not change the queue, and nothing plays after it.

## Queues

Whenever you play an album, a playlist or a track, DSOT starts a new queue. Playing a track of an album puts the whole album into the queue and starts at that track. When a track ends, the next one starts. If a file of it cannot be played, DSOT tries the next one, but gives up after five in a row.

Open **Queues** (on Android phones, the button at the top of the library or in the player) to see what is in the queue of this device. There you can:

- choose another track, move tracks, and remove them. Removing the track that plays does not stop it;
- **Shuffle:** put everything after the current track in a random order. This is an action and not a mode: the old order is gone, and pressing it again shuffles again. The current track and those before it stay where they are;
- **Loop:** switch between off, the queue (starts again after the last track), and this track (repeats it until you press next);
- **Sync to playlist:** replace what is in the queue by the tracks of a playlist. What plays now goes on, and stays in the queue even if it is not in the playlist;
- **Save as playlist:** create a playlist with what is in the queue.

The **…** button next to albums, tracks and recordings has **Play next** and **Add to queue**. If this device has no queue, they create one without playing it.

### Going On with a Queue

Every queue is saved with the track it was at, and synced to all of your devices. Under **Saved queues**, press **Resume** to go on with one, also if another device started it. It continues at the start of that track, not in the middle.

Each device remembers for itself which queue it uses. If two devices use the same one, changes on one of them show up on the other, and count from its next track on. They do not play in step.

### Fast Syncing

Changes to queues are synced half a second after the last one, instead of the usual 10 seconds, to devices that are online. So you can add tracks on your phone to what the computer in the living room is playing. This needs DSOT to be open on both, and is off if `network.auto_sync_debounce_secs` is `0`. See [Syncing Changes](./sync.md#syncing-changes).

### Which Queues Are Kept

When a device starts a new queue, old ones are deleted that

- are shorter than 30 minutes *and* have at most 4 tracks, or
- are the oldest ones, if there are more than 50.

Queues that a device is using are never deleted. You can change the limits under **Settings → Playback**, or in the [configuration](../reference/configuration.md#playback-playback). `0` turns a limit off.

## Playlists

Find them under **Playlists**, on Android as a tab of the library. You can create, rename, duplicate and delete them, and move or remove their tracks. To add something, use **Add to playlist** in the **…** menu next to an album, a track or a recording. A playlist can have the same track several times.

Playing a playlist starts a queue with its tracks. From then on, the two have nothing to do with each other: changing the playlist does not change the queue, and the other way round. Use **Sync to playlist** if you want that.

Playlists are synced like the rest of your library. If you change the same one on two devices while they are offline, both changes are kept, which can add a track twice.

## Files on Other Devices

If a track has several files, DSOT takes one that it can get at the moment, and prefers one that is close. The order is that of the [storage priorities](./how-it-works.md#3-storage-priorities--health): this device first, then your other devices, then the cloud.

A file that is not on this device is downloaded completely before it starts, and the player shows **Fetching the file…** until then. It stays in the download cache, so that the next time is fast. There is no setting yet to only do this on Wi-Fi. If no device that has the file can be reached, the player tells you.

## Formats

| Format | Desktop & CLI | Web | Android |
| --- | --- | --- | --- |
| FLAC, MP3, WAV, Ogg Vorbis, Opus | Yes | Depends on the browser; current ones know all of them | Yes |
| AAC (`.m4a`) | Only AAC-LC, the usual kind | Depends on the browser | Yes |
| ALAC (`.m4a`) | Yes | Safari | Depends on the phone |

DSOT never converts files. If a format is not known, the player says that the file cannot be played.

## Limits

- `dsot` from the Docker image cannot use `dsot play`, as a server has no speakers. Its web interface plays as usual.
- On Linux, `dsot` needs the ALSA library to start (`libasound2` on Debian, `libasound2t64` on newer Debian and Ubuntu, `alsa-lib` on Fedora), which desktops already have.
