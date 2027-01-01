package pt.davidpires.dsot.ui

import kotlinx.coroutines.ExperimentalCoroutinesApi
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
import pt.davidpires.dsot.ui.library.AlbumFacts
import pt.davidpires.dsot.ui.library.AlbumForm
import pt.davidpires.dsot.ui.library.AlbumViewModel
import pt.davidpires.dsot.ui.library.ComposerViewModel
import pt.davidpires.dsot.ui.library.PersonForm
import pt.davidpires.dsot.ui.library.VirtualEditionViewModel

@OptIn(ExperimentalCoroutinesApi::class)
class AlbumViewModelTest : ViewModelTest() {
    @Test
    fun `an album is edited, and only what changed is sent`() =
        test({ AlbumViewModel(repository) }) { model ->
            watch(model.release, model.people)
            model.showRelease("trust")
            advanceUntilIdle()
            val details = model.release.value.valueOrNull!!
            val album = details.releaseGroup!!
            val facts = AlbumFacts(album, details.composers, details.contributors)
            model.save(facts, AlbumForm(facts))
            advanceUntilIdle()
            assertFalse(called("updateReleaseGroup") || called("setAlbumComposers"))

            val form = AlbumForm(" Trust ", "2001", "live", listOf("satie"), listOf("bjork"))
            model.save(facts, form)
            advanceUntilIdle()
            val changed = model.release.value.valueOrNull!!
            val new = changed.releaseGroup!!
            assertEquals(listOf("Trust", "live", 2001), listOf(new.title, new.primaryType, new.firstReleaseYear))
            assertEquals(listOf("Satie"), changed.composers.map { it.name })
            assertEquals(listOf("Björk"), changed.contributors.map { it.name })

            val current = AlbumFacts(new, changed.composers, changed.contributors)
            model.save(current, AlbumForm("Trust", "", "live", emptyList(), emptyList()))
            advanceUntilIdle()
            assertNull(model.release.value.valueOrNull?.releaseGroup?.firstReleaseYear)
            assertTrue(called("setAlbumComposers trust-group []"))
            assertTrue(called("removeAlbumContributor trust-group bjork"))
        }

    @Test
    fun `a year has four digits`() {
        val form = AlbumForm("Trust", "", "album", emptyList(), emptyList())
        assertTrue(form.isValid && form.copy(year = " 1959 ").isValid)
        for (year in listOf("59", "x", "19599")) assertFalse(form.copy(year = year).isValid)
        assertFalse(form.copy(title = " ").isValid)
    }

    @Test
    fun `the default edition is set and cleared, and releases are deleted`() =
        test({ AlbumViewModel(repository) }) { model ->
            watch(model.album, model.release)
            model.showAlbum("trust-group")
            model.setDefault("trust-group", "trust")
            advanceUntilIdle()
            val default = { model.album.value.valueOrNull?.releaseGroup?.defaultReleaseId }
            assertEquals("trust", default())
            model.setDefault("trust-group", null)
            advanceUntilIdle()
            assertNull(default())
            model.showRelease("trust")
            advanceUntilIdle()
            var isClosed = false
            model.deleteRelease("trust") { isClosed = true }
            advanceUntilIdle()
            assertTrue(isClosed)
            assertEquals(Load.Ready(null), model.release.value)
            assertEquals(emptyList<String>(), messages)
        }

    @Test
    fun `composers are shown with albums, changed and deleted`() =
        test({ ComposerViewModel(repository) }) { model ->
            backend.composerLinks["trust-group"] = listOf("satie")
            watch(model.composer)
            model.show("satie")
            advanceUntilIdle()
            val albums = model.composer.value.valueOrNull?.albums
            assertEquals(listOf("Trust" to "Low"), albums?.map { it.title to it.artistName })
            model.update("satie", PersonForm("Erik Satie", "", "pianist"))
            advanceUntilIdle()
            assertTrue(called("updateComposer satie Erik Satie '' 'pianist'"))
            var isClosed = false
            model.delete("satie") { isClosed = true }
            advanceUntilIdle()
            assertTrue(isClosed && backend.composers.isEmpty())
            assertEquals(emptyList<String>(), messages)
        }

    @Test
    fun `a virtual edition is chosen, mapped and created`() =
        test({ VirtualEditionViewModel(repository) }) { model ->
            model.open("trust")
            advanceUntilIdle()
            val report = model.state.value.report!!
            assertEquals(listOf("m1", "m2"), report.candidates.map { it.externalId })
            model.preview(report.candidates[0])
            advanceUntilIdle()
            assertEquals(listOf("t1-recording", null), model.state.value.chosen)
            assertTrue(model.state.value.asDefault)
            model.choose(1, "t2-recording")
            var created: String? = null
            backend.failure = FfiException.Internal("disk full")
            model.create { created = it }
            advanceUntilIdle()
            assertEquals("disk full", model.state.value.problem)
            assertNull(created)
            backend.failure = null
            model.create { created = it }
            advanceUntilIdle()
            assertEquals("virtual", created)
            assertTrue(called("createVirtualEdition trust [t1-recording, t2-recording] true"))
            assertEquals("virtual", backend.groups[0].defaultReleaseId)
            model.back()
            assertNull(model.state.value.preview)
            assertEquals(report, model.state.value.report)
        }
}
