package pt.davidpires.dsot.ui

import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.advanceUntilIdle
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import pt.davidpires.dsot.ViewModelTest
import pt.davidpires.dsot.ffi.FfiException
import pt.davidpires.dsot.ui.catalog.CatalogViewModel
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.valueOrNull

@OptIn(ExperimentalCoroutinesApi::class)
class CatalogViewModelTest : ViewModelTest() {
    @Test
    fun `a release is found and imported`() = test({ CatalogViewModel(repository) }) { model ->
        model.search()
        advanceUntilIdle()
        assertNull(model.report.value)
        model.edit { it.copy(title = " Trust ", artist = " ", provider = "deezer") }
        model.search()
        advanceUntilIdle()
        assertTrue(called("catalogSearch Trust null deezer"))
        val report = model.report.value?.valueOrNull
        assertEquals("musicbrainz", report?.problems?.single()?.item)

        val changes = repository.changes.value
        model.import(report!!.results.single())
        advanceUntilIdle()
        assertEquals(setOf("deezer:1"), model.imported.value)
        assertEquals(listOf("Imported Trust by Low with 13 tracks"), messages)
        assertEquals("the library loads again", changes + 1, repository.changes.value)
    }

    @Test
    fun `a failed search is shown in place of results`() =
        test({ CatalogViewModel(repository) }) { model ->
            backend.failure = FfiException.Upstream("deezer: timed out")
            model.edit { it.copy(title = "Trust") }
            model.search()
            advanceUntilIdle()
            assertEquals(Load.Failed("deezer: timed out"), model.report.value)
        }
}
