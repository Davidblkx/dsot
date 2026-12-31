# Playing Music

DSOT plays one track at a time on every device. There are no queues or playlists yet.

| Where | How |
| --- | --- |
| **Desktop app** | Press **Play** next to a track, a recording, one of its files, or a search result. The sound comes from the app itself. |
| **Web interface** | The same buttons. The browser plays, and gets the file from the server. |
| **Android** | **Play** next to a track of an album, or next to a recording that you searched for. |
| **Android Auto** | Choose a track under **Artists** or **Albums**, or search for it. |
| **CLI** | `dsot play <ID>` with the id of a recording or an audio file. |

Tracks without a **Play** button have no audio file in your library.

## The Player

While there is a track, the player stays at the bottom of every page. It has play and pause, stop (which also closes it), and a slider to go to another position. On the desktop and in the web interface, it also has the volume, which is remembered on that device. On Android, use the volume keys.

On Android, music goes on in the background. You can control it from the notification, the lock screen, a headset or the car. It pauses when you unplug your headphones and for phone calls.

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
