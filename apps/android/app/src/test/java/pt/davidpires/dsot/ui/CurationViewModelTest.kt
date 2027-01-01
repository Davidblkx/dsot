package pt.davidpires.dsot.ui

import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.advanceUntilIdle
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import pt.davidpires.dsot.ViewModelTest
import pt.davidpires.dsot.ffi.Artist
import pt.davidpires.dsot.ffi.EnrichArtistRequest
import pt.davidpires.dsot.ffi.FfiException
import pt.davidpires.dsot.ui.common.valueOrNull
import pt.davidpires.dsot.ui.library.EnrichField
import pt.davidpires.dsot.ui.library.EnrichViewModel
import pt.davidpires.dsot.ui.library.LibraryViewModel
import pt.davidpires.dsot.ui.library.MergeViewModel

@OptIn(ExperimentalCoroutinesApi::class)
class CurationViewModelTest : ViewModelTest() {
    @Test
    fun `duplicates are reviewed and merged`() = test({ MergeViewModel(repository) }) { model ->
        backend.artists += Artist("low2", "Low!", null, null)
        watch(model.groups, model.artists)
        model.review(model.groups.value.valueOrNull!!.single().artists)
        advanceUntilIdle()
        val review = model.review.value!!
        assertEquals("low", review.targetId)
        assertEquals(2u, review.releaseCount)
        assertEquals(listOf("Low!", "Alias of Low!"), review.newAliases)

        // The one that stays has to be one of them.
        model.include("low", false)
        assertFalse(model.review.value!!.canMerge)
        model.include("low", true)
        var merged: Pair<String, List<String>>? = null
        model.merge { target, sources -> merged = target to sources }
        advanceUntilIdle()
        assertTrue(called("mergeArtists low [low2]"))
        assertEquals("low" to listOf("low2"), merged)
        assertNull(model.review.value)
        assertEquals(0, model.groups.value.valueOrNull?.size)
        assertEquals(2, model.artists.value.valueOrNull?.size)
        assertEquals(listOf("Merged 1 artist into Low, 1 alias added"), messages)
    }

    @Test
    fun `a failed merge can be tried again`() = test({ MergeViewModel(repository) }) { model ->
        watch(model.artists)
        model.toggle("low")
        model.toggle("bjork")
        assertEquals(setOf("low", "bjork"), model.selected.value)
        model.review(model.artists.value.valueOrNull!!)
        advanceUntilIdle()
        model.keep("low")
        backend.failure = FfiException.Unavailable("in use")
        model.merge { _, _ -> error("not merged") }
        advanceUntilIdle()
        assertEquals("in use", model.review.value?.problem)
        backend.failure = null
        model.merge { _, _ -> }
        advanceUntilIdle()
        assertTrue(called("mergeArtists low [bjork]"))
        assertEquals(emptySet<String>(), model.selected.value)
    }

    @Test
    fun `the library goes on with the remaining artist`() =
        test({ LibraryViewModel(repository) }) { model ->
            val opened = collect(model.opened)
            model.show("bjork")
            model.merged("low", listOf("other"))
            model.merged("low", listOf("bjork"))
            advanceUntilIdle()
            assertEquals(listOf("Artist:low"), opened)
        }

    @Test
    fun `only empty fields are filled unless asked for`() =
        test({ EnrichViewModel(repository) }) { model ->
            model.open("low")
            advanceUntilIdle()
            val report = model.state.value.report!!
            assertEquals("discogs", report.problems.single().item)
            model.setProvider("musicbrainz")
            model.search()
            advanceUntilIdle()
            assertTrue(called("searchCatalogArtists Low musicbrainz"))
            model.compare(report.results.single())
            advanceUntilIdle()
            val state = model.state.value
            // The name is the same, and there are a disambiguation and an alias already.
            assertFalse(state.suggestions.any { it.field == EnrichField.Name })
            assertEquals(setOf(EnrichField.SortName, EnrichField.Mbid, EnrichField.Source), state.chosen)
            assertEquals(listOf("LOW (US)"), state.newAliases)

            model.choose(EnrichField.Mbid, false)
            model.choose(EnrichField.Aliases, true)
            var isSaved = false
            model.apply { isSaved = true }
            advanceUntilIdle()
            assertTrue(isSaved)
            val expected = EnrichArtistRequest(
                sortName = "Low, The",
                addAliases = listOf("LOW (US)"),
                provider = "musicbrainz",
                externalId = "mb-low",
            )
            assertEquals(expected, backend.enriched.single())
        }

    @Test
    fun `another artist replaces a search that is not done`() =
        test({ EnrichViewModel(repository) }) { model ->
            model.open("low")
            model.open("bjork")
            advanceUntilIdle()
            assertEquals("Björk", model.state.value.query)
            assertFalse(called("searchCatalogArtists Low"))
            backend.failure = FfiException.Upstream("no internet")
            model.search()
            advanceUntilIdle()
            assertEquals("no internet", model.state.value.problem)
            assertFalse(model.state.value.isWorking)
        }
}
