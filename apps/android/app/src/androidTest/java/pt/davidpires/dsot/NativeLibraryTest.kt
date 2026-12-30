package pt.davidpires.dsot

import android.content.ComponentName
import android.content.Context
import androidx.media3.session.MediaBrowser
import androidx.media3.session.SessionToken
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import kotlinx.coroutines.guava.await
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import pt.davidpires.dsot.auto.DsotMediaLibraryService
import pt.davidpires.dsot.data.ConfigView
import pt.davidpires.dsot.data.text

/** Uses the native library on a device, without any other server or device. */
@RunWith(AndroidJUnit4::class)
class NativeLibraryTest {
    private val context: Context = InstrumentationRegistry.getInstrumentation().targetContext
    private val repository = context.services.repository

    @Test
    fun theLibraryWorksAndSurvivesARestart() = runBlocking {
        val name = "Test ${System.nanoTime()}"
        val artist = repository.write { createArtist(name) }
        repository.write { startNetwork() }
        assertTrue(repository.read { deviceInfo() }.online)
        repository.restart()
        assertEquals(listOf(artist), repository.read { search(name) }.artists)
        val music = repository.read { storageStatus() }.first { it.name == "default" }
        assertTrue("${music.unavailable}", music.managed && music.unavailable == null)
        val config = ConfigView.parse(repository.read { getConfigJson() }).config
        assertEquals(music.location, config.text("storage", "local", "default", "path"))
        repository.write { deleteArtist(artist.id) }
    }

    @Test
    fun carsCanBrowseAndSearch() = runBlocking {
        val name = "Auto ${System.nanoTime()}"
        val artist = repository.write { createArtist(name) }
        val service = ComponentName(context, DsotMediaLibraryService::class.java)
        val token = SessionToken(context, service)
        withContext(Dispatchers.Main) {
            val browser = MediaBrowser.Builder(context, token).buildAsync().await()
            val root = browser.getLibraryRoot(null).await().value!!
            val folders = browser.getChildren(root.mediaId, 0, 10, null).await().value!!
            assertEquals(listOf("artists", "albums"), folders.map { it.mediaId })
            browser.search(name, null).await()
            val found = browser.getSearchResult(name, 0, 10, null).await().value!!
            assertEquals(listOf("artist:${artist.id}"), found.map { it.mediaId })
            browser.release()
        }
        repository.write { deleteArtist(artist.id) }
        Unit
    }
}
