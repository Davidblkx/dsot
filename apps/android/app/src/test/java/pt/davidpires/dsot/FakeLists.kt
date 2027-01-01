package pt.davidpires.dsot

import pt.davidpires.dsot.ffi.FfiException
import pt.davidpires.dsot.ffi.ListItem
import pt.davidpires.dsot.ffi.LoopMode
import pt.davidpires.dsot.ffi.Playlist
import pt.davidpires.dsot.ffi.PlaylistDetails
import pt.davidpires.dsot.ffi.PlaylistSummary
import pt.davidpires.dsot.ffi.Queue
import pt.davidpires.dsot.ffi.QueueDetails
import pt.davidpires.dsot.ffi.QueueSummary
import pt.davidpires.dsot.ffi.StartQueueRequest

/** Playlists and queues in memory, which follow the rules of the real ones. */
class FakeLists(
    /** An item for a recording with an id of its own. */
    private val newItem: (recording: String, id: String) -> ListItem,
    private val recordingsOf: (release: String) -> List<String>,
) {
    val playlists = linkedMapOf<String, PlaylistDetails>()
    val queues = linkedMapOf<String, QueueDetails>()
    var activeId: String? = null
    private var count = 0

    private fun newId(kind: String) = "$kind${++count}"

    private fun items(recordings: List<String>) = recordings.map { newItem(it, newId("i")) }

    private fun <T> T?.found(): T = this ?: throw FfiException.NotFound("not found")

    private fun length(items: List<ListItem>) = items.sumOf { it.durationMs ?: 0u }

    private fun <T> List<T>.moved(from: Int, to: Int) =
        toMutableList().apply { add(to.coerceAtMost(size - 1), removeAt(from)) }

    fun playlist(id: String) = playlists[id].found()

    fun summaries() = playlists.values.map {
        PlaylistSummary(it.playlist, it.items.size.toUInt(), length(it.items))
    }

    fun create(name: String, description: String?, recordings: List<String>): PlaylistDetails {
        val playlist = Playlist(newId("p"), name, description)
        return PlaylistDetails(playlist, items(recordings)).also { playlists[playlist.id] = it }
    }

    fun rename(id: String, name: String?, description: String?): Playlist {
        val old = playlist(id)
        val new = Playlist(
            id,
            name ?: old.playlist.name,
            if (description == null) old.playlist.description else description.ifEmpty { null },
        )
        playlists[id] = old.copy(playlist = new)
        return new
    }

    private fun change(id: String, edit: (List<ListItem>) -> List<ListItem>): PlaylistDetails {
        val old = playlist(id)
        return old.copy(items = edit(old.items)).also { playlists[id] = it }
    }

    fun add(id: String, recordings: List<String>) = change(id) { it + items(recordings) }

    fun remove(id: String, item: String) = change(id) { all -> all.filter { it.id != item } }

    fun move(id: String, item: String, index: UInt) =
        change(id) { all -> all.moved(all.indexOfFirst { it.id == item }, index.toInt()) }

    fun queue(id: String): QueueDetails {
        val details = queues[id].found()
        return details.copy(queue = details.queue.copy(isActiveHere = id == activeId))
    }

    fun queueSummaries() = queues.keys.map { id ->
        val details = queue(id)
        val active = details.items.find { it.id == details.activeItemId }
        QueueSummary(details.queue, details.items.size.toUInt(), length(details.items), active?.title)
    }

    fun start(request: StartQueueRequest): QueueDetails {
        val recordings = request.playlistId?.let { id -> playlist(id).items.map { it.recordingId } }
            ?: request.releaseId?.let(recordingsOf) ?: request.recordingIds
        val items = items(recordings)
        val first = request.startIndex?.toInt()?.let(items::get)
            ?: request.startRecordingId?.let { id -> items.find { it.recordingId == id } }
            ?: items.find { it.playable } ?: throw FfiException.InvalidInput("nothing to play")
        val name = request.playlistId?.let { playlist(it).playlist.name } ?: request.releaseId
        return put(newId("q"), "Fold", name, items, first.id, request.playlistId)
            .also { activeId = it.queue.id }.let { queue(it.queue.id) }
    }

    /** A queue as it comes from a device. */
    fun put(
        id: String,
        device: String,
        name: String?,
        items: List<ListItem>,
        active: String?,
        source: String? = null,
    ): QueueDetails {
        val queue = Queue(id, name, device, 1_000, true, false, LoopMode.OFF, source)
        return QueueDetails(queue, items, active).also { queues[id] = it }
    }

    fun edit(id: String, edit: (QueueDetails) -> QueueDetails): QueueDetails {
        queues[id] = edit(queue(id))
        return queue(id)
    }

    fun enqueue(recordings: List<String>, next: Boolean): QueueDetails {
        val id = activeId ?: return start(StartQueueRequest(recordings))
        return edit(id) { old ->
            val at = if (next) old.items.indexOfFirst { it.id == old.activeItemId } + 1 else old.items.size
            old.copy(items = old.items.take(at) + items(recordings) + old.items.drop(at))
        }
    }

    fun moveInQueue(id: String, item: String, index: UInt) = edit(id) { old ->
        old.copy(items = old.items.moved(old.items.indexOfFirst { it.id == item }, index.toInt()))
    }

    /** Backwards is random enough. */
    fun shuffle(id: String) = edit(id) { old ->
        val done = old.items.indexOfFirst { it.id == old.activeItemId } + 1
        old.copy(items = old.items.take(done) + old.items.drop(done).reversed())
    }

    fun sync(id: String, playlist: String) = edit(id) { old ->
        val active = old.items.find { it.id == old.activeItemId }
        val new = items(playlist(playlist).items.map { it.recordingId })
        val same = new.find { it.recordingId == active?.recordingId }
        val kept = listOfNotNull(active.takeIf { same == null })
        old.copy(
            queue = old.queue.copy(sourcePlaylistId = playlist),
            items = kept + new.map { if (it == same && active != null) active else it },
        )
    }

    fun step(id: String, from: String?, ended: Boolean, forward: Boolean): ListItem? {
        val (queue, items, active) = queue(id)
        val at = items.indexOfFirst { it.id == (from ?: active) }
        val later = if (forward) items.drop(at + 1) else items.take(maxOf(at, 1)).reversed()
        val again = when {
            !forward || queue.loopMode == LoopMode.OFF -> emptyList()
            else -> items.take(at + 1)
        }
        val order = if (ended && queue.loopMode == LoopMode.TRACK) listOf(items[at]) else later + again
        val next = order.find { it.playable } ?: return null
        edit(id) { it.copy(activeItemId = next.id) }
        return next
    }
}
