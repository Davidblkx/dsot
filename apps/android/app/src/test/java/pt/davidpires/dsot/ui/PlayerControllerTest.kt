package pt.davidpires.dsot.ui

import androidx.lifecycle.ViewModelStore
import androidx.media3.common.Player
import java.io.IOException
import java.time.Duration
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowLooper.shadowMainLooper
import pt.davidpires.dsot.FakeDsotBackend
import pt.davidpires.dsot.FakePlayer
import pt.davidpires.dsot.auto.QueuePosition
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.ffi.StartQueueRequest
import pt.davidpires.dsot.ui.player.PlayerController
import pt.davidpires.dsot.ui.player.PlayerStatus
import pt.davidpires.dsot.ui.player.TrackInfo

@RunWith(RobolectricTestRunner::class)
@Config(application = android.app.Application::class)
class PlayerControllerTest {
    private val player = FakePlayer()
    private val backend = FakeDsotBackend()
    private val repository = DsotRepository(Dispatchers.Main) { backend }
    private val controller = PlayerController(repository) { player }
    private val state get() = controller.state.value
    private val canada = TrackInfo("Canada", "Low", "Trust")
    private val trust = StartQueueRequest(releaseId = "trust")

    private fun idle() = shadowMainLooper().idle()

    private fun assertStatus(expected: PlayerStatus) {
        idle()
        assertEquals(expected, state.status)
    }

    @Test
    fun `a track is fetched, played, paused, searched and stopped`() {
        assertStatus(PlayerStatus.Idle)
        controller.start(trust, "Trust")
        assertStatus(PlayerStatus.Fetching)
        val queue = checkNotNull(backend.activeQueue())
        assertEquals(QueuePosition(queue.queue.id, queue.activeItemId!!), state.position)
        assertEquals(canada, state.track)

        player.become(Player.STATE_READY)
        assertStatus(PlayerStatus.Playing)
        assertEquals(200_000L, state.durationMs)
        player.become(Player.STATE_READY, 1_500)
        shadowMainLooper().idleFor(Duration.ofMillis(600))
        assertTrue(state.positionMs >= 1_500)
        controller.togglePlayPause()
        assertStatus(PlayerStatus.Paused)
        controller.seekTo(60_000)
        idle()
        assertEquals(60_000L, state.positionMs)
        controller.togglePlayPause()
        assertStatus(PlayerStatus.Playing)

        player.become(Player.STATE_ENDED, 200_000)
        assertStatus(PlayerStatus.Stopped)
        assertEquals(0L, state.positionMs)
        controller.togglePlayPause()
        idle()
        assertEquals(0L, player.currentPosition)
        controller.stop()
        assertStatus(PlayerStatus.Idle)
        assertNull(state.track)
    }

    @Test
    fun `problems are shown, and it can be tried again`() {
        controller.start(StartQueueRequest(listOf("t1-recording")), "Canada")
        idle()
        player.fail("no device has this file")
        assertStatus(PlayerStatus.Error)
        assertEquals("no device has this file", state.error)
        controller.togglePlayPause()
        assertStatus(PlayerStatus.Fetching)
        assertNull(state.error)
    }

    @Test
    fun `a service that does not answer is a problem`() {
        val alone = PlayerController(repository) { throw IOException("no service") }
        idle()
        assertEquals(PlayerStatus.Idle, alone.state.value.status)
        alone.start(trust, "Trust")
        idle()
        assertEquals("no service", alone.state.value.error)
    }

    @Test
    fun `queues are resumed, and their items chosen`() {
        val items = backend.createPlaylist("Mix", null, listOf("t1-recording", "t2-recording")).items
        backend.lists.put("far", "Laptop", "Evening", items, items[1].id)
        controller.resume("far", "Evening")
        idle()
        assertEquals("Candy Girl", state.track?.title)
        assertEquals("far", backend.lists.activeId)
        controller.playItem("far", items[0])
        idle()
        assertEquals(QueuePosition("far", items[0].id), state.position)
        assertEquals(items[0].id, backend.lists.queue("far").activeItemId)
        controller.next()
        controller.previous()
        idle()
        assertEquals(listOf(Player.COMMAND_SEEK_TO_NEXT, Player.COMMAND_SEEK_TO_PREVIOUS), player.seeks)
    }

    @Test
    fun `a queue that cannot be started is a problem until it is closed`() {
        controller.resume("gone", "Evening")
        assertStatus(PlayerStatus.Error)
        assertEquals("not found", state.error)
        assertEquals("Evening", state.track?.title)
        controller.stop()
        assertStatus(PlayerStatus.Idle)
    }

    @Test
    fun `only the last choice is played`() {
        controller.start(trust, "Trust")
        controller.start(StartQueueRequest(listOf("t2-recording")), "Candy Girl")
        idle()
        assertEquals("Candy Girl", state.track?.title)
    }

    @Test
    fun `the player is let go with the screen`() {
        idle()
        ViewModelStore().apply { put("player", controller) }.clear()
        assertTrue(player.isReleased)
    }
}
