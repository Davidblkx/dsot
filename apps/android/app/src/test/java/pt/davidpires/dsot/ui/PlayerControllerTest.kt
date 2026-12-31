package pt.davidpires.dsot.ui

import androidx.lifecycle.ViewModelStore
import androidx.media3.common.Player
import java.io.IOException
import java.time.Duration
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowLooper.shadowMainLooper
import pt.davidpires.dsot.FakePlayer
import pt.davidpires.dsot.ui.player.PlayerController
import pt.davidpires.dsot.ui.player.PlayerStatus
import pt.davidpires.dsot.ui.player.TrackInfo

@RunWith(RobolectricTestRunner::class)
@Config(application = android.app.Application::class)
class PlayerControllerTest {
    private val player = FakePlayer()
    private val controller = PlayerController { player }
    private val state get() = controller.state.value
    private val canada = TrackInfo("Canada", "Low", "Trust")

    private fun idle() = shadowMainLooper().idle()

    private fun assertStatus(expected: PlayerStatus) {
        idle()
        assertEquals(expected, state.status)
    }

    @Test
    fun `a track is fetched, played, paused, searched and stopped`() {
        assertStatus(PlayerStatus.Idle)
        controller.playAsset("t1-asset", canada)
        assertStatus(PlayerStatus.Fetching)
        assertEquals("asset:t1-asset", player.currentMediaItem?.mediaId)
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
        controller.playRecording("t1-recording", TrackInfo("Canada"))
        idle()
        assertEquals("recording:t1-recording", player.currentMediaItem?.mediaId)
        player.fail("no device has this file")
        assertStatus(PlayerStatus.Error)
        assertEquals("no device has this file", state.error)
        controller.togglePlayPause()
        assertStatus(PlayerStatus.Fetching)
        assertNull(state.error)
    }

    @Test
    fun `a service that does not answer is a problem`() {
        val alone = PlayerController { throw IOException("no service") }
        idle()
        assertEquals(PlayerStatus.Idle, alone.state.value.status)
        alone.playAsset("t1-asset", canada)
        idle()
        assertEquals("no service", alone.state.value.error)
    }

    @Test
    fun `the player is let go with the screen`() {
        idle()
        ViewModelStore().apply { put("player", controller) }.clear()
        assertTrue(player.isReleased)
    }
}
