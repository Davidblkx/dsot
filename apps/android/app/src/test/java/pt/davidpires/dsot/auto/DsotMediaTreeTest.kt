package pt.davidpires.dsot.auto

import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import pt.davidpires.dsot.FakeDsotBackend
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.ffi.FfiException

@RunWith(RobolectricTestRunner::class)
@Config(application = android.app.Application::class)
class DsotMediaTreeTest {
    private val backend = FakeDsotBackend()

    private fun test(block: suspend TestScope.(DsotMediaTree) -> Unit) = runTest {
        val repository = DsotRepository(StandardTestDispatcher(testScheduler)) { backend }
        block(DsotMediaTree(repository))
    }

    private fun ids(items: List<MediaItem>?) = items?.map { it.mediaId }

    private fun MediaItem.isFolderOf(type: Int): Boolean = with(mediaMetadata) {
        isBrowsable == true && isPlayable == false && mediaType == type
    }

    @Test
    fun `the root has artists and albums`() = test { tree ->
        assertEquals("root", tree.root.mediaId)
        assertEquals(true, tree.root.mediaMetadata.isBrowsable)
        val (artists, albums) = tree.children("root")!!
        assertEquals("Artists", artists.mediaMetadata.title)
        assertTrue(artists.isFolderOf(MediaMetadata.MEDIA_TYPE_FOLDER_ARTISTS))
        assertTrue(albums.isFolderOf(MediaMetadata.MEDIA_TYPE_FOLDER_ALBUMS))
    }

    @Test
    fun `artists lead to their albums`() = test { tree ->
        val artists = tree.children("artists")!!
        assertEquals(listOf("artist:bjork", "artist:low"), ids(artists))
        assertTrue(artists[1].isFolderOf(MediaMetadata.MEDIA_TYPE_ARTIST))
        val albums = tree.children("artist:low")!!
        assertEquals(listOf("release:trust", "release:hey"), ids(albums))
        assertTrue(albums[0].isFolderOf(MediaMetadata.MEDIA_TYPE_ALBUM))
        assertEquals("Low", albums[0].mediaMetadata.artist)
        assertEquals(2002, albums[0].mediaMetadata.releaseYear)
        assertEquals(emptyList<String>(), ids(tree.children("artist:bjork")))
    }

    @Test
    fun `all albums are listed with their artist`() = test { tree ->
        val albums = tree.children("albums")!!
        assertEquals(listOf("release:hey", "release:trust"), ids(albums))
        assertEquals("Low", albums[0].mediaMetadata.artist)
    }

    @Test
    fun `tracks can be played and know everything about themselves`() = test { tree ->
        val tracks = tree.children("release:trust")!!
        assertEquals(listOf("track:t1", "track:t2"), ids(tracks))
        with(tracks[1].mediaMetadata) {
            assertEquals(true, isPlayable)
            assertEquals(MediaMetadata.MEDIA_TYPE_MUSIC, mediaType)
            assertEquals("Candy Girl", title)
            assertEquals("Low & Friends", artist)
            assertEquals("Low", albumArtist)
            assertEquals("Trust", albumTitle)
            assertEquals(2, trackNumber)
            assertEquals(200_000L, durationMs)
        }
        assertEquals("Low", tracks[0].mediaMetadata.artist)
    }

    @Test
    fun `items are found by their id`() = test { tree ->
        val ids = listOf("root", "artists", "albums", "artist:low", "release:hey", "track:t2")
        for (id in ids) assertEquals(id, tree.item(id)?.mediaId)
        assertEquals(200_000L, tree.item("track:t2")?.mediaMetadata?.durationMs)
        for (id in listOf("", "nothing", "genre:1", "track:gone")) assertNull(tree.item(id))
        for (id in listOf("", "nothing", "track:t1")) assertNull(tree.children(id))
    }

    @Test
    fun `deleted entries are not found`() {
        assertThrows(FfiException.NotFound::class.java) {
            test { tree -> tree.children("release:gone") }
        }
    }

    @Test
    fun `search finds artists, albums and tracks with their details`() = test { tree ->
        assertEquals(listOf("artist:low"), ids(tree.search("low")))
        assertEquals(listOf("release:trust"), ids(tree.search("trust")))
        val tracks = tree.search("can")
        assertEquals(listOf("track:t1", "track:t2"), ids(tracks))
        assertEquals("Trust", tracks[0].mediaMetadata.albumTitle)
        assertEquals(emptyList<String>(), ids(tree.search("zzz")))
    }

    @Test
    fun `pages never leave the list`() {
        val all = (1..5).toList()
        assertEquals(listOf(1, 2), all.page(0, 2))
        assertEquals(listOf(5), all.page(2, 2))
        assertEquals(all, all.page(0, Int.MAX_VALUE))
        for ((page, size) in listOf(3 to 2, Int.MAX_VALUE to Int.MAX_VALUE, -1 to 2, 0 to 0, 0 to -1)) {
            assertEquals(emptyList<Int>(), all.page(page, size))
        }
        assertEquals(emptyList<Int>(), emptyList<Int>().page(0, 10))
    }
}
