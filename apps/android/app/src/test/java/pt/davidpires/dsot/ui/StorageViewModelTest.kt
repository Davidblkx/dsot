package pt.davidpires.dsot.ui

import android.net.Uri
import java.io.File
import java.io.IOException
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.advanceUntilIdle
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import pt.davidpires.dsot.ViewModelTest
import pt.davidpires.dsot.ui.common.valueOrNull
import pt.davidpires.dsot.ui.storage.StorageViewModel
import pt.davidpires.dsot.ui.storage.summary

/** With Robolectric, as `Uri` is a class of Android. */
@OptIn(ExperimentalCoroutinesApi::class)
@RunWith(RobolectricTestRunner::class)
class StorageViewModelTest : ViewModelTest() {
    @get:Rule
    val folder = TemporaryFolder()
    private val uri = Uri.parse("content://music")
    private var copy: () -> File? = { null }

    private fun test(block: suspend TestScope.(StorageViewModel) -> Unit) =
        test({ StorageViewModel(repository, { copy() }, dispatcher) }, block)

    private fun organized() = backend.calls.filter { it.startsWith("storageOrganize") }

    @Test
    fun `volumes are shown and scanned`() = test { model ->
        watch(model.storages)
        assertEquals(listOf("default"), model.storages.value.valueOrNull?.managed)
        model.scan("nas")
        advanceUntilIdle()
        assertEquals(1u, model.scanned.value?.added)
        model.scan()
        advanceUntilIdle()
        assertTrue(called("storageScan [nas] false") && called("storageScan [] false"))
        model.prune()
        advanceUntilIdle()
        assertEquals(listOf("Deleted 1 download, 1.0 KiB are free"), messages)
    }

    @Test
    fun `mirroring is watched only while it is shown`() = test { model ->
        val shown = backgroundScope.launch { model.mirror.collect {} }
        val asked = { backend.calls.count { it == "mirrorStatus" } }
        advanceTimeBy(1_000)
        assertEquals("To default: 0 files copied (0 B), 1 pending", summary(model.shownMirror()))
        assertEquals(1, asked())
        backend.mirror = backend.mirror.copy(active = true, currentVolume = "nas")
        advanceTimeBy(15_000)
        assertEquals("nas", model.shownMirror().currentVolume)
        val before = asked()
        advanceTimeBy(10_000)
        assertEquals("more often while something happens", before + 5, asked())
        shown.cancel()
        advanceTimeBy(6_000) // a rotated screen is back sooner
        val after = asked()
        advanceTimeBy(60_000)
        assertEquals(after, asked())
    }

    @Test
    fun `a mirror run can be started`() = test { model ->
        model.mirrorNow()
        model.mirrorNow()
        assertTrue(model.mirroring.value)
        assertFalse("other things can be done", model.busy.value)
        advanceUntilIdle()
        assertFalse(model.mirroring.value)
        assertEquals(listOf("mirrorNow null"), backend.calls.filter { it.startsWith("mirrorNow") })
        assertEquals(listOf("1 file copied, 2 not available right now"), messages)
    }

    private fun StorageViewModel.shownMirror() = checkNotNull(mirror.value.valueOrNull)

    @Test
    fun `files are only renamed after a preview with the same options`() = test { model ->
        model.startOrganizing("default")
        model.organize()
        advanceUntilIdle()
        assertEquals(listOf("storageOrganize default true false"), organized())
        assertEquals(1, model.organizing.value?.preview?.planned?.size)

        model.setWriteTags(true)
        assertNull(model.organizing.value?.preview)
        advanceUntilIdle()
        model.organize()
        advanceUntilIdle()
        val expected = listOf("storageOrganize default true true", "storageOrganize default false true")
        assertEquals(expected, organized().drop(1))
        assertEquals(1u, model.organizing.value?.done?.moved)
        model.organize()
        advanceUntilIdle()
        assertEquals("nothing without a new preview", 3, organized().size)
    }

    @Test
    fun `a picked folder is copied, previewed and imported`() = test { model ->
        val copied = folder.newFolder("Trust").apply { resolve("CD1").mkdir() }
        copy = { copied }
        model.pick(uri, "default")
        advanceUntilIdle()
        model.editImport { it.copy(releaseRef = " deezer:1 ") }
        model.import(dryRun = true)
        advanceUntilIdle()
        assertEquals(true, model.importing.value?.report?.dryRun)
        assertTrue(backend.calls.last { "importDirectory" in it }.contains("releaseRef=deezer:1"))
        model.import(dryRun = false)
        advanceUntilIdle()
        val waiting = copied.resolve("waiting.flac").apply { writeText("x") }
        model.stopImporting()
        advanceUntilIdle()
        assertTrue("files of the inbox stay", waiting.exists())
        assertFalse(copied.resolve("CD1").exists())
    }

    @Test
    fun `a copy that was not imported is deleted`() = test { model ->
        val copied = folder.newFolder("Trust").apply { resolve("1.flac").writeText("x") }
        copy = { copied }
        model.pick(uri, "default")
        advanceUntilIdle()
        assertNotNull(model.importing.value)
        model.stopImporting()
        advanceUntilIdle()
        assertFalse(copied.exists())
    }

    @Test
    fun `folders without music or access are told`() = test { model ->
        model.pick(uri, "default")
        advanceUntilIdle()
        copy = { throw IOException("This folder cannot be read") }
        model.pick(uri, "default")
        advanceUntilIdle()
        assertNull(model.importing.value)
        val expected = listOf("There is no music in this folder.", "This folder cannot be read")
        assertEquals(expected, messages)
    }
}
