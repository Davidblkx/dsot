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
import pt.davidpires.dsot.ffi.Release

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
    fun `an album opens its default edition, or offers all of them`() = test { tree ->
        backend.releases += Release("deluxe", "trust-group", "Trust (Deluxe)", "2012", null, null, null)
        backend.contributorLinks["hey-group"] = listOf("bjork")
        assertEquals(listOf("release:trust", "release:deluxe", "release:hey"), ids(tree.children("artist:low")))
        backend.groups.replaceAll {
            if (it.id == "trust-group") it.copy(defaultReleaseId = "deluxe", firstReleaseYear = 2001) else it
        }
        val albums = tree.children("artist:low")!!
        assertEquals(listOf("release:deluxe", "release:hey"), ids(albums))
        assertEquals("Trust", albums[0].mediaMetadata.title)
        assertEquals(2001, albums[0].mediaMetadata.releaseYear)
        assertEquals(listOf("release:hey", "release:deluxe"), ids(tree.children("albums")))
        val guest = tree.children("artist:bjork")!!
        assertEquals(listOf("release:hey" to "Low"), guest.map { it.mediaId to it.mediaMetadata.artist })
    }

    @Test
    fun `tracks that editions share are found once`() = test { tree ->
        backend.tracks += backend.tracks[0].copy(id = "t9", releaseId = "hey")
        assertEquals(listOf("track:t1"), ids(tree.search("canada")))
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
        assertEquals("dsot://recording/t1-recording", source(tracks[0]))
        // Without a file, there is nothing that a car could do with it.
        assertEquals(false, tree.item("track:t3")?.mediaMetadata?.isPlayable)
        assertEquals(emptyList<String>(), ids(tree.search("diamond")))
    }

    private fun source(item: MediaItem?) = item?.localConfiguration?.uri?.toString()

    private fun asked(id: String, title: String? = null) = MediaItem.Builder().setMediaId(id)
        .setMediaMetadata(MediaMetadata.Builder().setTitle(title).build()).build()

    @Test
    fun `the player learns where a track is`() = test { tree ->
        val track = tree.playable(asked("track:t1"))
        assertEquals("dsot://recording/t1-recording", source(track))
        assertEquals("Canada", track?.mediaMetadata?.title)
        val asset = tree.playable(asked("asset:t1-asset", "Canada"))
        assertEquals("dsot://asset/t1-asset", source(asset))
        assertEquals("Canada", asset?.mediaMetadata?.title)
        assertEquals("dsot://recording/x", source(tree.playable(asked("recording:x", "X"))))
        val recording = tree.playable(asked("recording:t1-recording"))
        assertEquals("Trust", recording?.mediaMetadata?.albumTitle)
        for (id in listOf("", "release:trust", "track:t3", "track:gone")) {
            assertNull(tree.playable(asked(id)))
        }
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
