package pt.davidpires.dsot.auto

import androidx.annotation.OptIn
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowLooper.shadowMainLooper
import pt.davidpires.dsot.FakeDsotBackend
import pt.davidpires.dsot.FakePlayer
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.ffi.LoopMode
import pt.davidpires.dsot.ffi.StartQueueRequest

@OptIn(UnstableApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(application = android.app.Application::class)
class QueuePlayerTest {
    private val backend = FakeDsotBackend()
    private val inner = FakePlayer()
    private var awake = 0
    private val repository = DsotRepository(Dispatchers.Main) { backend }
    private val player =
        QueuePlayer(inner, repository, CoroutineScope(Dispatchers.Main)) { awake += 1 }
    private lateinit var queueId: String

    private fun idle() = shadowMainLooper().idle()

    private val title: String?
        get() {
            idle()
            return player.currentMediaItem?.mediaMetadata?.title?.toString()
        }

    /** Plays Canada, Candy Girl, and one without a file. */
    private fun start(loop: LoopMode = LoopMode.OFF) {
        val queue = backend.startQueue(StartQueueRequest(releaseId = "trust"))
        queueId = queue.queue.id
        backend.setQueueLoop(queueId, loop)
        play(checkNotNull(queue.activeItem).toMediaItem(queueId))
    }

    private fun play(item: MediaItem) {
        player.setMediaItem(item)
        player.prepare()
        player.play()
        idle()
        inner.become(Player.STATE_READY)
        idle()
    }

    private fun end() {
        idle()
        inner.become(Player.STATE_READY)
        idle()
        inner.become(Player.STATE_ENDED)
        idle()
    }

    private val activeTitle: String?
        get() = backend.lists.queue(queueId).activeItem?.title

    @Test
    fun `tracks follow each other until the end of the queue`() {
        start()
        end()
        assertEquals("Candy Girl", title)
        assertEquals("Candy Girl", activeTitle)
        assertEquals(Player.STATE_BUFFERING, player.playbackState)
        assertTrue(player.playWhenReady)
        assertEquals(1, awake)
        end()
        // The last one has no file, so this one stays.
        assertEquals("Candy Girl", title)
        assertEquals(Player.STATE_ENDED, player.playbackState)
    }

    @Test
    fun `a looped queue starts again`() {
        start(LoopMode.QUEUE)
        end()
        end()
        assertEquals("Canada", title)
    }

    @Test
    fun `a looped track is repeated until the user goes on`() {
        start(LoopMode.TRACK)
        end()
        assertEquals("Canada", title)
        assertEquals(Player.STATE_BUFFERING, player.playbackState)
        player.seekToNext()
        assertEquals("Candy Girl", title)
    }

    @Test
    fun `buttons go to the next and previous track`() {
        start()
        assertTrue(player.isCommandAvailable(Player.COMMAND_SEEK_TO_NEXT))
        assertTrue(player.isCommandAvailable(Player.COMMAND_SEEK_TO_PREVIOUS))
        player.seekToNext()
        assertEquals("Candy Girl", title)
        player.seekToPrevious()
        assertEquals("Canada", title)
        assertEquals("Canada", activeTitle)
        player.seekToNext()
        player.seekToNext()
        // There is nothing else to play.
        assertNull(title)
    }

    @Test
    fun `another device decides what is next`() {
        start()
        backend.enqueue(listOf("t1-recording"), true)
        end()
        assertEquals("Canada", title)
        end()
        assertEquals("Candy Girl", title)
        backend.deleteQueue(queueId)
        end()
        assertEquals("Candy Girl", title)
        player.seekToNext()
        assertEquals("Candy Girl", title)
    }

    @Test
    fun `only tracks that nobody asked for are skipped if they cannot be played`() {
        start(LoopMode.QUEUE)
        inner.fail("no device has this file")
        assertEquals("Canada", title)
        assertEquals("no device has this file", player.playerError?.message)
        play(checkNotNull(player.currentMediaItem))
        end()
        assertEquals("Candy Girl", title)
        inner.fail("no device has this file")
        assertEquals("Canada", title)
        repeat(10) {
            inner.fail("no device has this file")
            idle()
        }
        val steps = backend.calls.count { it.startsWith("nextQueueItem") }
        assertEquals("gives up", 5, steps)
        assertEquals("no device has this file", player.playerError?.message)
    }

    @Test
    fun `what is not in a queue has nothing after it`() {
        play(MediaItem.Builder().setMediaId("other").build())
        assertFalse(backend.calls.any { it.startsWith("nextQueueItem") })
        end()
        assertEquals("other", player.currentMediaItem?.mediaId)
        assertTrue(backend.calls.isEmpty())
    }

    @Test
    fun `positions are read from ids`() {
        val position = QueuePosition("q", "i")
        assertEquals(position, QueuePosition.parse(position.mediaId))
        for (id in listOf("", "queue:q", "queue-item:q", "track:q/i")) assertNull(QueuePosition.parse(id))
    }
}
