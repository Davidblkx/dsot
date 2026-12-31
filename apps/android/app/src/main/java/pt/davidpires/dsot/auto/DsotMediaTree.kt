package pt.davidpires.dsot.auto

import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import pt.davidpires.dsot.data.DsotBackend
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.ffi.ArtistSummary
import pt.davidpires.dsot.ffi.RecordingDetails
import pt.davidpires.dsot.ffi.Release
import pt.davidpires.dsot.ffi.ReleaseDetails
import pt.davidpires.dsot.ffi.Track

/**
 * The library as media players and cars browse it: `root` → `artists` → `artist:<id>` →
 * `release:<id>` → `track:<id>`, and `root` → `albums` → `release:<id>`. Only tracks with a file
 * are listed. The app itself plays `asset:<id>` and `recording:<id>`.
 */
class DsotMediaTree(private val repository: DsotRepository) {
    val root: MediaItem = folder(ROOT, "DSOT", MediaMetadata.MEDIA_TYPE_FOLDER_MIXED)
    private val artists = folder(ARTISTS, "Artists", MediaMetadata.MEDIA_TYPE_FOLDER_ARTISTS)
    private val albums = folder(ALBUMS, "Albums", MediaMetadata.MEDIA_TYPE_FOLDER_ALBUMS)

    /** `null` if there is nothing with this id. Fails if an entry was deleted. */
    suspend fun item(mediaId: String): MediaItem? = when (mediaId) {
        ROOT -> root
        ARTISTS -> artists
        ALBUMS -> albums
        else -> {
            val (kind, id) = split(mediaId)
            when (kind) {
                ARTIST -> repository.read { getArtist(id).artist }.let { artistItem(it.id, it.name) }
                RELEASE -> repository.read { getRelease(id) }.toItem()
                TRACK -> repository.read { track(id) }
                RECORDING -> repository.read { getRecording(id) }.toItem()
                else -> null
            }
        }
    }

    /** What the player needs to play an item that a controller asks for. `null` if it cannot be. */
    suspend fun playable(item: MediaItem): MediaItem? {
        val (kind, id) = split(item.mediaId)
        val isKnown = kind == ASSET || (kind == RECORDING && item.mediaMetadata.title != null)
        if (isKnown) return item.from(kind, id)
        return item(item.mediaId)?.takeIf { it.mediaMetadata.isPlayable == true }
    }

    /** `null` if there is no folder with this id. */
    suspend fun children(mediaId: String): List<MediaItem>? = when (mediaId) {
        ROOT -> listOf(artists, albums)
        ARTISTS -> repository.read { listArtists() }.sortedBy(::sortKey).map { artistItem(it.id, it.name) }
        ALBUMS -> repository.read { albums() }
        else -> {
            val (kind, id) = split(mediaId)
            when (kind) {
                ARTIST -> repository.read {
                    val artist = getArtist(id).artist
                    listReleases(artistId = id).sortedBy { it.releaseDate }.map { it.toItem(artist.name) }
                }
                RELEASE -> repository.read { getRelease(id) }.trackItems()
                else -> null
            }
        }
    }

    /** Artists, albums and tracks, in this order. */
    suspend fun search(query: String): List<MediaItem> = repository.read {
        val found = search(query)
        // Tracks are found without their artist, album and duration.
        val releases = (found.releases.map { it.id } + found.tracks.map { it.releaseId })
            .distinct()
            .associateWith { getRelease(it) }
        found.artists.map { artistItem(it.id, it.name) } +
            found.releases.map { releases.getValue(it.id).toItem() } +
            found.tracks.mapNotNull { releases.getValue(it.releaseId).trackItem(it.id) }
                .filter { it.mediaMetadata.isPlayable == true }
    }

    private fun DsotBackend.albums(): List<MediaItem> {
        val artists = listArtists().associateBy { it.id }
        val artistOf = listReleaseGroups().associate { it.id to artists[it.artistId] }
        return listReleases()
            .sortedBy { it.title.lowercase() }
            .map { it.toItem(artistOf[it.releaseGroupId]?.name) }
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

private fun artistItem(id: String, name: String): MediaItem =
    mediaItem("${DsotMediaTree.ARTIST}:$id", browsable(name, MediaMetadata.MEDIA_TYPE_ARTIST))

private fun Release.toItem(artist: String?): MediaItem = mediaItem(
    "${DsotMediaTree.RELEASE}:$id",
    browsable(title, MediaMetadata.MEDIA_TYPE_ALBUM)
        .setArtist(artist)
        .setSubtitle(artist)
        .setAlbumTitle(title)
        .setReleaseYear(year()),
)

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
