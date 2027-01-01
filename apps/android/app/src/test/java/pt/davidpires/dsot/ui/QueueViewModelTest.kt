package pt.davidpires.dsot.ui

import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.advanceUntilIdle
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import pt.davidpires.dsot.ViewModelTest
import pt.davidpires.dsot.ffi.ListItem
import pt.davidpires.dsot.ffi.LoopMode
import pt.davidpires.dsot.ffi.StartQueueRequest
import pt.davidpires.dsot.ui.common.valueOrNull
import pt.davidpires.dsot.ui.playlist.PlaylistForm
import pt.davidpires.dsot.ui.playlist.PlaylistViewModel
import pt.davidpires.dsot.ui.queue.Chosen
import pt.davidpires.dsot.ui.queue.QueueViewModel

@OptIn(ExperimentalCoroutinesApi::class)
class QueueViewModelTest : ViewModelTest() {
    private val canada = Chosen("Canada", listOf("t1-recording"))
    private val candy = Chosen("Candy Girl", listOf("t2-recording"))

    private fun titles(items: List<ListItem>?) = items?.map { it.title }

    private val QueueViewModel.titles get() = titles(active.value.valueOrNull?.items)

    private fun start() = backend.startQueue(StartQueueRequest(releaseId = "trust")).queue.id

    @Test
    fun `the queue is shuffled after the current track, looped and reordered`() =
        test({ QueueViewModel(repository) }) { model ->
            watch(model.active, model.saved)
            assertNull(model.active.value.valueOrNull)
            val id = start()
            model.shuffle(id)
            advanceUntilIdle()
            assertEquals(listOf("Canada", "Time Is the Diamond", "Candy Girl"), model.titles)
            val item = model.active.value.valueOrNull!!.items[2]
            model.move(id, item.id, 0)
            advanceUntilIdle()
            assertEquals(listOf("Candy Girl", "Canada", "Time Is the Diamond"), model.titles)
            model.remove(id, item.id)
            advanceUntilIdle()
            assertEquals(listOf("Canada", "Time Is the Diamond"), model.titles)
            for (expected in listOf(LoopMode.QUEUE, LoopMode.TRACK, LoopMode.OFF)) {
                model.nextLoop(id, model.active.value.valueOrNull!!.queue.loopMode)
                advanceUntilIdle()
                assertEquals(expected, model.active.value.valueOrNull!!.queue.loopMode)
            }
            assertEquals(emptyList<Any>(), model.saved.value.valueOrNull)
        }

    @Test
    fun `recordings are added next or at the end`() = test({ QueueViewModel(repository) }) { model ->
        watch(model.active)
        start()
        model.enqueue(canada, next = false)
        advanceUntilIdle()
        model.enqueue(candy, next = true)
        advanceUntilIdle()
        assertEquals(
            listOf("Canada", "Candy Girl", "Candy Girl", "Time Is the Diamond", "Canada"),
            model.titles,
        )
        assertEquals(
            listOf("\u201cCanada\u201d was added to the queue.", "\u201cCandy Girl\u201d plays next."),
            messages,
        )
    }

    @Test
    fun `queues become playlists, and playlists queues`() = test({ QueueViewModel(repository) }) { model ->
        watch(model.active, model.playlists)
        val id = start()
        model.saveAsPlaylist(id, " Mix ")
        advanceUntilIdle()
        val saved = model.playlists.value.valueOrNull!!.single()
        assertEquals("Mix" to 3u, saved.playlist.name to saved.trackCount)
        model.addToNewPlaylist(candy, "Short")
        advanceUntilIdle()
        val short = model.playlists.value.valueOrNull!!.last()
        model.addToPlaylist(canada, short)
        advanceUntilIdle()
        assertEquals("\u201cCanada\u201d was added to \u201cShort\u201d.", messages.last())
        assertEquals("the queue is not touched", 3, model.titles?.size)
        model.syncToPlaylist(id, short.playlist.id)
        advanceUntilIdle()
        assertEquals(listOf("Candy Girl", "Canada"), model.titles)
        assertEquals("Canada", backend.lists.queue(id).let { q -> q.items.find { it.id == q.activeItemId } }?.title)
    }

    @Test
    fun `old queues are listed and deleted, and problems told`() =
        test({ QueueViewModel(repository) }) { model ->
            watch(model.active, model.saved)
            val old = start()
            start()
            model.retry()
            advanceUntilIdle()
            assertEquals(listOf(old), model.saved.value.valueOrNull?.map { it.queue.id })
            model.delete(old)
            advanceUntilIdle()
            assertEquals(emptyList<Any>(), model.saved.value.valueOrNull)
            model.shuffle("gone")
            advanceUntilIdle()
            assertEquals(listOf("not found"), messages)
        }

    @Test
    fun `playlists are created, changed, duplicated and deleted`() =
        test({ PlaylistViewModel(repository) }) { model ->
            watch(model.playlists, model.playlist)
            var opened: String? = null
            model.create(PlaylistForm(" Mix ", " ")) { opened = it }
            advanceUntilIdle()
            val id = checkNotNull(opened)
            assertEquals(true, called("createPlaylist Mix null"))
            backend.addToPlaylist(id, listOf("t1-recording", "t2-recording"))
            model.show(id)
            model.update(id, PlaylistForm("Road", "Long"))
            advanceUntilIdle()
            val shown = model.playlist.value.valueOrNull!!
            assertEquals("Road" to "Long", shown.playlist.name to shown.playlist.description)
            model.move(id, shown.items[1].id, 0)
            advanceUntilIdle()
            assertEquals(listOf("Candy Girl", "Canada"), titles(model.playlist.value.valueOrNull?.items))
            model.remove(id, shown.items[1].id)
            advanceUntilIdle()
            model.duplicate(id) { opened = it }
            advanceUntilIdle()
            assertEquals(listOf("Canada"), titles(backend.lists.playlist(opened!!).items))
            var closed = false
            model.delete(id) { closed = true }
            advanceUntilIdle()
            assertEquals(true, closed)
            assertEquals(listOf("Road (copy)"), model.playlists.value.valueOrNull?.map { it.playlist.name })
            assertEquals(emptyList<String>(), messages)
        }
}
