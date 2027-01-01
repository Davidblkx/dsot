package pt.davidpires.dsot.auto

import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import pt.davidpires.dsot.ffi.ListItem
import pt.davidpires.dsot.ffi.Queue
import pt.davidpires.dsot.ffi.QueueDetails

const val QUEUE_ITEM = "queue-item"

/** An item of a queue, which says what comes next. */
data class QueuePosition(val queueId: String, val itemId: String) {
    val mediaId: String get() = "$QUEUE_ITEM:$queueId/$itemId"

    companion object {
        /** `null` for everything that is not in a queue. */
        fun parse(mediaId: String): QueuePosition? {
            if (!mediaId.startsWith("$QUEUE_ITEM:")) return null
            val parts = mediaId.substringAfter(':').split('/')
            return if (parts.size == 2) QueuePosition(parts[0], parts[1]) else null
        }
    }
}

val MediaItem.queuePosition: QueuePosition?
    get() = QueuePosition.parse(mediaId)

fun ListItem.toMediaItem(queueId: String): MediaItem = MediaItem.Builder()
    .setMediaId(QueuePosition(queueId, id).mediaId)
    .setMediaMetadata(
        MediaMetadata.Builder()
            .setTitle(title)
            .setArtist(artist)
            .setAlbumTitle(releaseTitle)
            .setDurationMs(durationMs?.toLong())
            .setMediaType(MediaMetadata.MEDIA_TYPE_MUSIC)
            .setIsBrowsable(false)
            .setIsPlayable(playable)
            .build(),
    )
    .build()
    .from(RECORDING, recordingId)

val Queue.title: String
    get() = name ?: "Queue"

/** What to play of a queue. `null` if it is empty. */
val QueueDetails.activeItem: ListItem?
    get() = items.find { it.id == activeItemId }
