package pt.davidpires.dsot.ui.queue

import androidx.compose.runtime.compositionLocalOf
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.StateFlow
import pt.davidpires.dsot.data.DsotBackend
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.ffi.LoopMode
import pt.davidpires.dsot.ffi.PlaylistSummary
import pt.davidpires.dsot.ffi.QueueDetails
import pt.davidpires.dsot.ffi.QueueSummary
import pt.davidpires.dsot.ui.common.DsotViewModel
import pt.davidpires.dsot.ui.common.Load

/** How often to look for changes that other devices made. */
const val QUEUE_REFRESH_MS = 5_000L

/** Recordings that something is done with, and how to call them. */
data class Chosen(val title: String, val recordingIds: List<String>)

/** Changes queues from anywhere. `null` where that is not possible, as in previews. */
val LocalQueues = compositionLocalOf<QueueViewModel?> { null }

/** The queue that this device uses, and the ones of all devices. */
class QueueViewModel(repository: DsotRepository) : DsotViewModel(repository) {
    /** `null` if there is none. */
    val active: StateFlow<Load<QueueDetails?>> = loaded { repository.read { activeQueue() } }

    val saved: StateFlow<Load<List<QueueSummary>>> = loaded {
        repository.read { listQueues() }.filter { !it.queue.isActiveHere }
    }
    val playlists: StateFlow<Load<List<PlaylistSummary>>> = loaded {
        repository.read { listPlaylists() }
    }

    /** Never ends. */
    suspend fun watch() {
        while (true) {
            delay(QUEUE_REFRESH_MS)
            retry()
        }
    }

    private fun change(action: DsotBackend.() -> Unit) = act { repository.write(action) }

    fun move(queueId: String, itemId: String, index: Int) =
        change { reorderQueueItem(queueId, itemId, index.toUInt()) }

    fun remove(queueId: String, itemId: String) = change { removeQueueItem(queueId, itemId) }

    /** Puts everything after the current track in another order, for good. */
    fun shuffle(queueId: String) = change { shuffleQueue(queueId) }

    fun nextLoop(queueId: String, mode: LoopMode) {
        val modes = LoopMode.entries
        change { setQueueLoop(queueId, modes[(mode.ordinal + 1) % modes.size]) }
    }

    fun syncToPlaylist(queueId: String, playlistId: String) =
        change { syncQueueToPlaylist(queueId, playlistId) }

    fun saveAsPlaylist(queueId: String, name: String) = act {
        val saved = repository.write { saveQueueAsPlaylist(queueId, name.trim()) }
        say("Saved as the playlist \u201c${saved.playlist.name}\u201d.")
    }

    fun delete(queueId: String) = change { deleteQueue(queueId) }

    /** Add to the queue that this device uses, or start one without playing it. */
    fun enqueue(chosen: Chosen, next: Boolean) = act {
        repository.write { enqueue(chosen.recordingIds, next) }
        say("\u201c${chosen.title}\u201d ${if (next) "plays next" else "was added to the queue"}.")
    }

    fun addToPlaylist(chosen: Chosen, playlist: PlaylistSummary) = act {
        repository.write { addToPlaylist(playlist.playlist.id, chosen.recordingIds) }
        added(chosen, playlist.playlist.name)
    }

    fun addToNewPlaylist(chosen: Chosen, name: String) = act {
        val created = repository.write { createPlaylist(name.trim(), null, chosen.recordingIds) }
        added(chosen, created.playlist.name)
    }

    private fun added(chosen: Chosen, playlist: String) =
        say("\u201c${chosen.title}\u201d was added to \u201c$playlist\u201d.")
}
