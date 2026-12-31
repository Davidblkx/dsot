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
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.valueOrNull
import pt.davidpires.dsot.ui.library.ArtistForm
import pt.davidpires.dsot.ui.library.LibraryViewModel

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
    fun `an artist is shown with releases and their tracks`() = test { model ->
        watch(model.page, model.expanded)
        model.show("low")
        model.toggle("trust")
        advanceUntilIdle()
        assertEquals(listOf("trust", "hey"), model.page.value.valueOrNull?.releases?.map { it.id })
        assertEquals(3, model.expanded.value.valueOrNull?.get("trust")?.tracks?.size)
        model.toggle("trust")
        advanceUntilIdle()
        assertEquals(emptyMap<String, Any>(), model.expanded.value.valueOrNull)
    }

    @Test
    fun `search results open their artist with the tracks`() = test { model ->
        watch(model.expanded)
        val opened = collect(model.opened)
        model.openRelease("hey")
        advanceUntilIdle()
        model.openRecording("t1-recording")
        advanceUntilIdle()
        model.openReleaseGroup("trust-group", "low")
        advanceUntilIdle()
        assertEquals(listOf("low", "low", "low"), opened)
        assertEquals(setOf("hey", "trust"), model.expanded.value.valueOrNull?.keys)
        model.deleteRelease("hey")
        advanceUntilIdle()
        assertEquals(setOf("trust"), model.expanded.value.valueOrNull?.keys)
    }

    @Test
    fun `artists are created, changed and deleted`() = test { model ->
        watch(model.artists, model.page)
        val opened = collect(model.opened)
        model.create(ArtistForm(" Mimi Parker ", "", " "))
        advanceUntilIdle()
        assertEquals("new", opened.single())
        assertEquals(3, model.artists.value.valueOrNull?.size)
        assertNull(backend.artists.last().disambiguation)
        model.update("low", ArtistForm("Low", "", "band"))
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
        model.create(ArtistForm("x"))
        advanceUntilIdle()
        assertEquals(listOf("name must not be empty"), messages)
        assertFalse(model.busy.value)
    }
}
