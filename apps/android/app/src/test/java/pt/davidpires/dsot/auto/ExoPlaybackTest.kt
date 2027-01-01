package pt.davidpires.dsot.auto

import android.net.Uri
import android.os.Looper
import androidx.annotation.OptIn
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSpec
import java.io.File
import java.io.InterruptedIOException
import java.time.Duration
import java.util.concurrent.CountDownLatch
import java.util.concurrent.atomic.AtomicReference
import kotlin.concurrent.thread
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowLooper.shadowMainLooper
import pt.davidpires.dsot.FakeDsotBackend
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.ffi.StartQueueRequest

@OptIn(UnstableApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(application = android.app.Application::class)
class ExoPlaybackTest {
    @get:Rule
    val folder = TemporaryFolder()

    private val backend = FakeDsotBackend()
    private val repository = DsotRepository { backend }
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val resolver = TrackResolver(repository, scope)

    private fun resolve(uri: String): Uri = resolver.resolveDataSpec(DataSpec(Uri.parse(uri))).uri

    private fun await(what: String, condition: () -> Boolean) {
        val end = System.nanoTime() + 10_000_000_000
        while (!condition()) {
            check(System.nanoTime() < end) { "never happened: $what" }
            // The clock stands still otherwise, and the player waits for it.
            shadowMainLooper().idleFor(Duration.ofMillis(10))
            Thread.sleep(5)
        }
    }

    @Test
    fun `assets and recordings become files`() {
        backend.audio = folder.newFile("a b.flac")
        val file = Uri.fromFile(backend.audio)
        assertEquals(file, resolve("dsot://asset/t1-asset"))
        assertEquals(file, resolve("dsot://asset/t1-asset"))
        assertEquals(file, resolve("dsot://recording/t1-recording"))
        assertEquals(file, resolve(file.toString()))
        val expected = listOf("preparePlayback t1-asset", "prepareRecordingPlayback t1-recording")
        assertEquals(expected, backend.calls)
        // It was removed from the cache meanwhile.
        backend.audio.delete()
        resolve("dsot://recording/t1-recording")
        assertEquals(3, backend.calls.size)
    }

    @Test
    fun `files that no device has are explained`() {
        val problem = assertThrows(TrackUnavailable::class.java) { resolve("dsot://recording/t3-recording") }
        assertEquals("no device has this file", problem.message)
        assertThrows(TrackUnavailable::class.java) { resolve("dsot://asset/gone") }
    }

    @Test
    fun `a download that nobody waits for is given up`() {
        backend.download = CountDownLatch(1)
        val problem = AtomicReference<Throwable>()
        val loading = thread {
            problem.set(runCatching { resolve("dsot://asset/t1-asset") }.exceptionOrNull())
        }
        await("the download") { "preparePlayback t1-asset" in backend.calls }
        loading.interrupt()
        loading.join(5_000)
        assertTrue(problem.get() is InterruptedIOException)
        assertEquals("cancelPlaybackPreparation", backend.calls.last())
    }

    private fun play(id: String): Player {
        val context = RuntimeEnvironment.getApplication()
        val player = ExoPlayback(context, repository, scope, CoroutineScope(Dispatchers.Main)).createPlayer(Looper.getMainLooper())
        player.setMediaItem(MediaItem.Builder().setMediaId("x").build().from(RECORDING, id))
        player.prepare()
        player.play()
        return player
    }

    @Test
    fun `the player fetches a file and reads it`() {
        backend.audio = File(folder.root, "a.wav").apply { writeBytes(silence(seconds = 2)) }
        backend.download = CountDownLatch(1)
        val player = play("t1-recording")
        await("the download") { backend.calls.isNotEmpty() }
        assertEquals(Player.STATE_BUFFERING, player.playbackState)
        backend.download?.countDown()
        await("the length") { player.duration == 2_000L }
        player.release()
    }

    @Test
    fun `the player says why it cannot play`() {
        val player = play("t3-recording")
        await("the problem") { player.playerError != null }
        assertEquals("no device has this file", player.playerError?.message)
        // It is asked only once.
        assertEquals(1, backend.calls.size)
        player.stop()

        backend.audio = folder.newFile("a.xyz").apply { writeText("not music") }
        player.setMediaItem(MediaItem.EMPTY.from(RECORDING, "t1-recording"))
        player.prepare()
        await("the other problem") { player.playerError?.message?.startsWith("This file") == true }
        player.release()
    }

    @Test
    fun `the next track starts when one ends`() {
        backend.audio = File(folder.root, "a.wav").apply { writeBytes(silence(seconds = 1)) }
        val queue = backend.startQueue(StartQueueRequest(releaseId = "trust"))
        val player = play("t1-recording")
        player.setMediaItem(checkNotNull(queue.activeItem).toMediaItem(queue.queue.id))
        player.prepare()
        await("the second track") { player.mediaMetadata.title == "Candy Girl" }
        await("the end") { player.playbackState == Player.STATE_ENDED }
        assertEquals("Candy Girl", player.mediaMetadata.title)
        player.release()
    }

    /** A WAV file with one channel and 8 kHz. */
    private fun silence(seconds: Int): ByteArray {
        val size = seconds * 16_000
        val header = java.nio.ByteBuffer.allocate(44).order(java.nio.ByteOrder.LITTLE_ENDIAN)
        header.put("RIFF".toByteArray()).putInt(36 + size).put("WAVEfmt ".toByteArray()).putInt(16)
        header.putShort(1).putShort(1).putInt(8_000).putInt(16_000).putShort(2).putShort(16)
        header.put("data".toByteArray()).putInt(size)
        return header.array() + ByteArray(size)
    }
}
