package pt.davidpires.dsot.ui

import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.advanceUntilIdle
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import pt.davidpires.dsot.ViewModelTest
import pt.davidpires.dsot.ffi.FfiException
import pt.davidpires.dsot.ffi.Release
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.valueOrNull
import pt.davidpires.dsot.ui.library.AlbumOrder
import pt.davidpires.dsot.ui.library.LibraryKind
import pt.davidpires.dsot.ui.library.LibraryViewModel
import pt.davidpires.dsot.ui.library.PersonForm
import pt.davidpires.dsot.ui.library.about
import pt.davidpires.dsot.ui.library.key
import pt.davidpires.dsot.ui.library.parseKey

@OptIn(ExperimentalCoroutinesApi::class)
class LibraryViewModelTest : ViewModelTest() {
    private fun test(block: suspend kotlinx.coroutines.test.TestScope.(LibraryViewModel) -> Unit) =
        test({ LibraryViewModel(repository) }, block)

    @Test
    fun `artists are sorted by their sort name`() = test { model ->
        watch(model.artists)
        assertEquals(listOf("Björk", "Low"), model.artists.value.valueOrNull?.map { it.name })
    }

    @Test
    fun `a failure can be tried again`() = test { model ->
        backend.failure = FfiException.Unavailable("the library is in use")
        watch(model.artists)
        assertEquals(Load.Failed("the library is in use"), model.artists.value)
        backend.failure = null
        model.retry()
        advanceUntilIdle()
        assertEquals(2, model.artists.value.valueOrNull?.size)
    }

    @Test
    fun `search waits until typing stops`() = test { model ->
        watch(model.results)
        assertNull(model.results.value.valueOrNull)
        for (text in listOf("c", "ca", "can ")) {
            model.setQuery(text)
            advanceTimeBy(100)
        }
        advanceUntilIdle()
        assertEquals(listOf("search can"), backend.calls.filter { it.startsWith("search") })
        assertEquals(2, model.results.value.valueOrNull?.recordings?.size)
        model.setQuery("")
        advanceUntilIdle()
        assertEquals(Load.Ready(null), model.results.value)
    }

    @Test
    fun `an artist is shown with albums by kind`() = test { model ->
        backend.groups.replaceAll { if (it.id == "hey-group") it.copy(primaryType = "live") else it }
        backend.contributorLinks["trust-group"] = listOf("bjork")
        watch(model.page)
        model.show("low")
        advanceUntilIdle()
        val own = model.page.value.valueOrNull!!.discography
        assertEquals(listOf("Trust"), own.albums.map { it.title })
        assertEquals(listOf("Hey What"), own.liveAlbums.map { it.title })
        model.show("bjork")
        advanceUntilIdle()
        val guest = model.page.value.valueOrNull!!.discography
        assertEquals(listOf("Trust"), guest.appearsOn.map { it.title })
    }

    @Test
    fun `albums are sorted, and open their edition`() = test { model ->
        backend.releases += Release("deluxe", "trust-group", "Trust (Deluxe)", "2012", null, null, null)
        watch(model.albums)
        val albums = model.albums.value.valueOrNull!!
        val titles = { order: AlbumOrder -> order.sort(albums).map { it.title } }
        assertEquals(listOf("Hey What", "Trust"), titles(AlbumOrder.Title))
        assertEquals(listOf("Trust", "Hey What"), titles(AlbumOrder.Year))
        assertEquals(listOf("Trust", "Hey What"), titles(AlbumOrder.Recent))
        assertEquals(listOf("Album:trust-group", "Release:hey"), albums.map { it.key })
        assertEquals("Low · 2002 · 2 editions", albums[0].about())
        assertEquals("2021", albums[1].about(withArtist = false))
    }

    @Test
    fun `search results open what they belong to`() = test { model ->
        val opened = collect(model.opened)
        model.openRecording("t1-recording")
        advanceUntilIdle()
        model.openAlbum("trust-group")
        advanceUntilIdle()
        assertEquals(listOf("Release:trust", "Release:trust"), opened)
        assertEquals(LibraryKind.Release to "trust", parseKey(opened[0]))
        assertNull(parseKey("Genre:1"))
    }

    @Test
    fun `composers are created and listed`() = test { model ->
        watch(model.composers)
        val opened = collect(model.opened)
        model.createComposer(PersonForm("Ravel", " ", ""))
        advanceUntilIdle()
        assertEquals(listOf("Composer:new"), opened)
        val names = model.composers.value.valueOrNull?.map { it.composer.name }
        assertEquals(listOf("Ravel", "Satie"), names)
        assertNull(backend.composers.last().sortName)
    }

    @Test
    fun `artists are created, changed and deleted`() = test { model ->
        watch(model.artists, model.page)
        val opened = collect(model.opened)
        model.create(PersonForm(" Mimi Parker ", "", " "))
        advanceUntilIdle()
        assertEquals("Artist:new", opened.single())
        assertEquals(3, model.artists.value.valueOrNull?.size)
        assertNull(backend.artists.last().disambiguation)
        model.update("low", PersonForm("Low", "", "band"))
        advanceUntilIdle()
        assertTrue(called("updateArtist low Low '' 'band'"))
        model.show("low")
        advanceUntilIdle()
        var isClosed = false
        model.delete("low") { isClosed = true }
        advanceUntilIdle()
        assertTrue(isClosed)
        assertEquals(Load.Ready(null), model.page.value)
        assertEquals(emptyList<String>(), messages)
    }

    @Test
    fun `a failed change is told and does not block the next one`() = test { model ->
        backend.failure = FfiException.InvalidInput("name must not be empty")
        model.create(PersonForm("x"))
        advanceUntilIdle()
        assertEquals(listOf("name must not be empty"), messages)
        assertFalse(model.busy.value)
    }
}
