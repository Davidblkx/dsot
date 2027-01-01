package pt.davidpires.dsot.auto

import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import pt.davidpires.dsot.data.DsotBackend
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.ffi.AlbumSummary
import pt.davidpires.dsot.ffi.ArtistSummary
import pt.davidpires.dsot.ffi.Playlist
import pt.davidpires.dsot.ffi.PlaylistSummary
import pt.davidpires.dsot.ffi.QueueDetails
import pt.davidpires.dsot.ffi.QueueSummary
import pt.davidpires.dsot.ffi.RecordingDetails
import pt.davidpires.dsot.ffi.Release
import pt.davidpires.dsot.ffi.ReleaseDetails
import pt.davidpires.dsot.ffi.StartQueueRequest
import pt.davidpires.dsot.ffi.Track
import pt.davidpires.dsot.ui.common.plural

/**
 * The library as media players and cars browse it: `root` → `artists` → `artist:<id>` →
 * `release:<id>` → `track:<id>`, `root` → `albums` → `release:<id>`, `root` → `playlists` →
 * `playlist:<id>`, and `root` → `queues` → `queue:<id>`. Only tracks with a file are listed.
 * The app itself plays `queue-item:<queue>/<item>`.
 */
class DsotMediaTree(private val repository: DsotRepository) {
    val root: MediaItem = folder(ROOT, "DSOT", MediaMetadata.MEDIA_TYPE_FOLDER_MIXED)
    private val artists = folder(ARTISTS, "Artists", MediaMetadata.MEDIA_TYPE_FOLDER_ARTISTS)
    private val albums = folder(ALBUMS, "Albums", MediaMetadata.MEDIA_TYPE_FOLDER_ALBUMS)
    private val playlists = folder(PLAYLISTS, "Playlists", MediaMetadata.MEDIA_TYPE_FOLDER_PLAYLISTS)
    private val queues = folder(QUEUES, "Queues", MediaMetadata.MEDIA_TYPE_FOLDER_PLAYLISTS)

    /** `null` if there is nothing with this id. Fails if an entry was deleted. */
    suspend fun item(mediaId: String): MediaItem? = when (mediaId) {
        ROOT -> root
        ARTISTS -> artists
        ALBUMS -> albums
        PLAYLISTS -> playlists
        QUEUES -> queues
        else -> {
            val (kind, id) = split(mediaId)
            when (kind) {
                ARTIST -> repository.read { getArtist(id).artist }.let { artistItem(it.id, it.name) }
                RELEASE -> repository.read { getRelease(id) }.toItem()
                TRACK -> repository.read { track(id) }
                RECORDING -> repository.read { getRecording(id) }.toItem()
                PLAYLIST -> repository.read { listPlaylists() }.find { it.playlist.id == id }?.toItem()
                QUEUE -> repository.read { listQueues() }.find { it.queue.id == id }?.toItem()
                else -> null
            }
        }
    }

    /**
     * What the player needs to play something. Starts a queue or goes on with one, so that there
     * is something after it. `null` if it cannot be played.
     */
    suspend fun play(mediaId: String): MediaItem? {
        QueuePosition.parse(mediaId)?.let { (queue, item) ->
            return repository.read { getQueue(queue) }.items.find { it.id == item }?.toMediaItem(queue)
        }
        val (kind, id) = split(mediaId)
        val details = when (kind) {
            QUEUE -> repository.write { resumeQueue(id) }
            PLAYLIST -> repository.write { startQueue(StartQueueRequest(playlistId = id)) }
            RELEASE -> repository.write { startQueue(StartQueueRequest(releaseId = id)) }
            RECORDING -> repository.write { startQueue(StartQueueRequest(listOf(id))) }
            TRACK -> repository.write { startAt(id) }
            else -> null
        }
        return details?.let { it.activeItem?.toMediaItem(it.queue.id) }
    }

    /** The whole release, from this track on. */
    private fun DsotBackend.startAt(trackId: String): QueueDetails? {
        val track = listTracks().find { it.id == trackId } ?: return null
        return startQueue(
            StartQueueRequest(releaseId = track.releaseId, startRecordingId = track.recordingId),
        )
    }

    /** `null` if there is no folder with this id. */
    suspend fun children(mediaId: String): List<MediaItem>? = when (mediaId) {
        ROOT -> listOf(artists, albums, playlists, queues)
        ARTISTS -> repository.read { listArtists() }.sortedBy(::sortKey).map { artistItem(it.id, it.name) }
        ALBUMS -> repository.read { items(listAlbums().sortedBy { it.title.lowercase() }) }
        PLAYLISTS -> repository.read { listPlaylists() }.filter { it.trackCount > 0u }.map { it.toItem() }
        QUEUES -> repository.read { listQueues() }.filter { it.trackCount > 0u }.map { it.toItem() }
        else -> {
            val (kind, id) = split(mediaId)
            when (kind) {
                ARTIST -> repository.read {
                    val albums = with(getArtist(id).discography) {
                        (albums + liveAlbums + epsAndSingles + compilationsAndSoundtracks)
                            .sortedBy { it.effectiveYear ?: Int.MAX_VALUE } + appearsOn
                    }
                    items(albums)
                }
                RELEASE -> repository.read { getRelease(id) }.trackItems()
                else -> null
            }
        }
    }

    /** Artists, albums, playlists and tracks, in this order. */
    suspend fun search(query: String): List<MediaItem> = repository.read {
        val found = search(query)
        // Tracks are found without their artist, album and duration.
        val releases = (found.releases.map { it.id } + found.tracks.map { it.releaseId })
            .distinct()
            .associateWith { getRelease(it) }
        found.artists.map { artistItem(it.id, it.name) } +
            found.releases.map { releases.getValue(it.id).toItem() } +
            found.playlists.map { playlistItem(it, null) } +
            // Editions of an album share their recordings.
            found.tracks.distinctBy { it.recordingId }.mapNotNull { releases.getValue(it.releaseId).trackItem(it.id) }
                .filter { it.mediaMetadata.isPlayable == true }
    }

    /** The edition that the user prefers of each album, or all of them if there is none. */
    private fun DsotBackend.items(albums: List<AlbumSummary>): List<MediaItem> = albums.flatMap { album ->
        val artist = album.artistName.ifEmpty { null }
        val edition = album.effectiveReleaseId
        if (edition != null) listOf(albumItem(edition, album.title, artist, album.effectiveYear))
        else listReleases(releaseGroupId = album.id).sortedBy { it.releaseDate }.map { it.toItem(artist) }
    }

    private fun DsotBackend.track(id: String): MediaItem? {
        val track = listTracks().find { it.id == id } ?: return null
        return getRelease(track.releaseId).trackItem(id)
    }

    companion object {
        const val ROOT = "root"
        const val ARTISTS = "artists"
        const val ALBUMS = "albums"
        const val ARTIST = "artist"
        const val RELEASE = "release"
        const val TRACK = "track"
        const val PLAYLISTS = "playlists"
        const val QUEUES = "queues"
        const val PLAYLIST = "playlist"
        const val QUEUE = "queue"
    }
}

/** One page of a list. Pages start at 0, and those after the end are empty. */
fun <T> List<T>.page(page: Int, pageSize: Int): List<T> {
    if (page < 0 || pageSize <= 0) return emptyList()
    val start = page.toLong() * pageSize
    if (start >= size) return emptyList()
    return subList(start.toInt(), minOf(start + pageSize, size.toLong()).toInt())
}

private fun split(mediaId: String): Pair<String, String> =
    mediaId.substringBefore(':') to mediaId.substringAfter(':', "")

private fun sortKey(artist: ArtistSummary) = (artist.sortName ?: artist.name).lowercase()

private fun mediaItem(id: String, metadata: MediaMetadata.Builder) =
    MediaItem.Builder().setMediaId(id).setMediaMetadata(metadata.build()).build()

private fun browsable(title: String, type: Int) = MediaMetadata.Builder()
    .setTitle(title)
    .setMediaType(type)
    .setIsBrowsable(true)
    .setIsPlayable(false)

private fun folder(id: String, title: String, type: Int) = mediaItem(id, browsable(title, type))

/** Plays as a whole, so that one touch in a car is enough. */
private fun listItem(id: String, title: String, subtitle: String?) = mediaItem(
    id,
    MediaMetadata.Builder()
        .setTitle(title)
        .setSubtitle(subtitle)
        .setMediaType(MediaMetadata.MEDIA_TYPE_PLAYLIST)
        .setIsBrowsable(false)
        .setIsPlayable(true),
)

private fun playlistItem(playlist: Playlist, about: String?) =
    listItem("${DsotMediaTree.PLAYLIST}:${playlist.id}", playlist.name, about ?: playlist.description)

private fun PlaylistSummary.toItem() = playlistItem(playlist, plural(trackCount, "track"))

private fun QueueSummary.toItem(): MediaItem {
    val about = listOfNotNull(queue.deviceName, activeTrackTitle?.let { "at \u201c$it\u201d" })
    return listItem("${DsotMediaTree.QUEUE}:${queue.id}", queue.title, about.joinToString(" · "))
}

private fun artistItem(id: String, name: String): MediaItem =
    mediaItem("${DsotMediaTree.ARTIST}:$id", browsable(name, MediaMetadata.MEDIA_TYPE_ARTIST))

private fun albumItem(release: String, title: String, artist: String?, year: Int?): MediaItem =
    mediaItem(
        "${DsotMediaTree.RELEASE}:$release",
        browsable(title, MediaMetadata.MEDIA_TYPE_ALBUM)
            .setArtist(artist)
            .setSubtitle(artist)
            .setAlbumTitle(title)
            .setReleaseYear(year),
    )

private fun Release.toItem(artist: String?): MediaItem = albumItem(id, title, artist, year())

private fun Release.year(): Int? = releaseDate?.take(4)?.toIntOrNull()

private fun ReleaseDetails.toItem(): MediaItem = release.toItem(artist?.name)

private fun ReleaseDetails.trackItems(): List<MediaItem> =
    tracks.filter { it.playableAssetId != null }.map { trackItem(it) }

private fun RecordingDetails.toItem(): MediaItem = mediaItem(
    "$RECORDING:${recording.id}",
    MediaMetadata.Builder()
        .setTitle(recording.title)
        .setArtist(artist?.name)
        .setAlbumTitle(releases.firstOrNull()?.title)
        .setDurationMs(recording.durationMs?.toLong())
        .setMediaType(MediaMetadata.MEDIA_TYPE_MUSIC)
        .setIsBrowsable(false)
        .setIsPlayable(playableAssetId != null),
).from(RECORDING, recording.id)

private fun ReleaseDetails.trackItem(id: String): MediaItem? =
    tracks.find { it.id == id }?.let { trackItem(it) }

private fun ReleaseDetails.trackItem(track: Track): MediaItem {
    val performer = track.artist ?: artist?.name
    return mediaItem(
        "${DsotMediaTree.TRACK}:${track.id}",
        MediaMetadata.Builder()
            .setTitle(track.title)
            .setArtist(performer)
            .setAlbumTitle(release.title)
            .setAlbumArtist(artist?.name)
            .setDiscNumber(track.discNumber.toInt())
            .setTrackNumber(track.position.toInt())
            .setDurationMs(track.durationMs?.toLong())
            .setReleaseYear(release.year())
            .setMediaType(MediaMetadata.MEDIA_TYPE_MUSIC)
            .setIsBrowsable(false)
            .setIsPlayable(track.playableAssetId != null),
    ).from(RECORDING, track.recordingId)
}
