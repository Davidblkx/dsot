package pt.davidpires.dsot.ui

import java.io.File
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import pt.davidpires.dsot.ViewModelTest
import pt.davidpires.dsot.ffi.InboxItem
import pt.davidpires.dsot.ffi.InboxStatus
import pt.davidpires.dsot.ffi.Problem
import pt.davidpires.dsot.ffi.WaitingAlbum
import pt.davidpires.dsot.ui.common.valueOrNull
import pt.davidpires.dsot.ui.inbox.InboxViewModel

@OptIn(ExperimentalCoroutinesApi::class)
class InboxViewModelTest : ViewModelTest() {
    @get:Rule
    val folder = TemporaryFolder()

    private fun test(block: suspend TestScope.(InboxViewModel) -> Unit) =
        test({ InboxViewModel(repository, folder.root.resolve("Import")) }, block)

    private fun waiting(source: File, isHere: Boolean): InboxItem {
        val album = WaitingAlbum("Trust", source.path, isHere, listOf("deezer:1"))
        return InboxItem("i9", "file", "…", InboxStatus.PENDING, null, album)
            .also { backend.inbox += it }
    }

    @Test
    fun `entries move between the tabs`() = test { model ->
        watch(model.items)
        assertEquals(1, model.items.value.valueOrNull?.size)
        model.fail("i1")
        advanceUntilIdle()
        assertEquals(0, model.items.value.valueOrNull?.size)
        model.filter(InboxStatus.FAILED)
        advanceUntilIdle()
        assertEquals("i1", model.items.value.valueOrNull?.single()?.id)
        model.capture("link", " https://example.org ")
        advanceUntilIdle()
        assertEquals("https://example.org", model.items.value.valueOrNull?.single()?.content)
        model.delete("i2")
        model.filter(InboxStatus.FAILED)
        advanceUntilIdle()
        model.reopen("i1")
        advanceUntilIdle()
        assertEquals(InboxStatus.PENDING, backend.inbox.single().status)
    }

    @Test
    fun `an entry is resolved with something of the library`() = test { model ->
        watch(model.items)
        model.findTargets("trust")
        advanceUntilIdle()
        val targets = model.targets.value.orEmpty()
        assertEquals(listOf("Release: Trust", "Group: Trust"), targets.map { it.label })
        model.resolve("i1", targets.first())
        advanceUntilIdle()
        assertEquals("trust", backend.inbox.single().resolvedId)
    }

    @Test
    fun `a suggestion without files only imports the release`() = test { model ->
        model.importSuggestion(waiting(File("/laptop/Trust"), isHere = false), "deezer:1")
        advanceUntilIdle()
        assertTrue(called("catalogImport deezer:1") && called("resolveInbox i9 trust"))
        assertFalse(called("importDirectory"))
    }

    @Test
    fun `a suggestion takes the files along, and moves them if they are copies`() = test { model ->
        val copy = folder.root.resolve("Import/Trust/CD1").apply { mkdirs() }.parentFile!!
        model.importSuggestion(waiting(copy, isHere = true), "deezer:1")
        advanceUntilIdle()
        assertTrue(backend.calls.last { "importDirectory" in it }.contains("moveFiles=true"))
        assertFalse("empty copies are removed", copy.exists())
        assertEquals("Imported Trust", messages.last())

        val own = folder.newFolder("Trust")
        backend.importProblem = Problem("1.flac", "unreadable")
        model.importSuggestion(waiting(own, isHere = true), "deezer:1")
        advanceUntilIdle()
        assertTrue(backend.calls.last { "importDirectory" in it }.contains("moveFiles=false"))
        assertTrue(own.exists())
        assertEquals("1.flac: unreadable", messages.last())
    }
}
