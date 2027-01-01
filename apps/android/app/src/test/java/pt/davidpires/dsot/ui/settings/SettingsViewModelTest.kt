package pt.davidpires.dsot.ui.settings

import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.serialization.json.JsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import pt.davidpires.dsot.ViewModelTest
import pt.davidpires.dsot.data.Update
import pt.davidpires.dsot.data.UpdateChecker
import pt.davidpires.dsot.data.flag
import pt.davidpires.dsot.data.section
import pt.davidpires.dsot.data.text
import pt.davidpires.dsot.data.with
import pt.davidpires.dsot.ffi.FfiException
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.valueOrNull

@OptIn(ExperimentalCoroutinesApi::class)
class SettingsViewModelTest : ViewModelTest() {
    @get:Rule
    val folder = TemporaryFolder()
    private val log by lazy { folder.root.resolve("dsot.log") }

    private val warnings = """[
        {"kind":"unknown_key","key":"colour"},
        {"kind":"invalid_value","key":"log.level","reason":"expected info"}
    ]"""

    @Before
    fun setConfig() {
        backend.config = """{"config":$CONFIG,"warnings":$warnings}"""
    }

    private fun test(block: suspend TestScope.(SettingsViewModel) -> Unit) =
        test({ SettingsViewModel(repository, log, dispatcher) }, block)

    private val SettingsViewModel.now get() = state.value.valueOrNull!!

    @Test
    fun `settings are shown with problems of the file`() = test { model ->
        val expected =
            listOf("colour is not a known setting.", "log.level is ignored: expected info")
        assertEquals(expected, model.now.saved.warnings)
        assertFalse(model.now.hasChanges)
        model.save()
        advanceUntilIdle()
        assertFalse(called("patchConfigJson"))
    }

    @Test
    fun `shared settings are saved without a restart`() = test { model ->
        assertEquals(emptyList<String>(), model.now.saved.overridden)
        model.set(JsonPrimitive(7), "playback", "queue_max_saved")
        backend.config =
            """{"config":$CONFIG,"warnings":[],"synced_keys":["playback.queue_max_saved"],
                "env_overridden_keys":["github.repo"],"restart_required":false}"""
        model.save()
        advanceUntilIdle()
        assertTrue(called("""patchConfigJson {"playback":{"queue_max_saved":7}}"""))
        assertEquals(listOf("github.repo"), model.now.saved.overridden)
        assertFalse(backend.isClosed)
    }

    @Test
    fun `updates are looked for when asked`() {
        var answer = """{"version":"0.6.0","notes":"News"}"""
        val updates = UpdateChecker { answer }
        test({ SettingsViewModel(repository, log, dispatcher, updates) }) { model ->
            assertNull(model.update.value)
            model.checkForUpdates("0.5.0")
            assertEquals(Load.Loading, model.update.value)
            advanceUntilIdle()
            assertEquals(Load.Ready(Update("0.6.0", "News")), model.update.value)
            model.checkForUpdates("0.6.0")
            advanceUntilIdle()
            assertEquals(Load.Ready(null), model.update.value)
            answer = "nothing"
            model.checkForUpdates("0.6.0")
            advanceUntilIdle()
            assertTrue(model.update.value is Load.Failed)
        }
    }

    @Test
    fun `changes are discarded or saved and used`() = test { model ->
        model.set("Tab", "device", "name")
        assertTrue(model.now.hasChanges)
        model.discard()
        assertEquals("Fold", model.now.edited.text("device", "name"))

        model.set("Tab", "device", "name")
        val changed = CONFIG.with(listOf("device", "name"), JsonPrimitive("Tab"))
        backend.config = """{"config":$changed,"warnings":[],"restart_required":true}"""
        model.save()
        advanceUntilIdle()
        assertTrue(called("""patchConfigJson {"device":{"name":"Tab"}}"""))
        assertFalse(model.now.hasChanges)
        assertTrue("opened again with the new settings", backend.isClosed)
        assertEquals(listOf("Saved"), messages)
    }

    @Test
    fun `a refused change stays on the screen`() = test { model ->
        model.set("", "device", "name")
        backend.failure = FfiException.InvalidInput("device.name must not be empty")
        model.save()
        advanceUntilIdle()
        assertEquals(listOf("device.name must not be empty"), messages)
        assertTrue(model.now.hasChanges)
    }

    @Test
    fun `the log is written to a file of the app`() = test { model ->
        model.setLogFile(true)
        assertEquals(log.path, model.now.patch.text("log", "file"))
        val changed = CONFIG.with(listOf("log", "file"), JsonPrimitive(log.path))
        backend.config = """{"config":$changed,"warnings":[]}"""
        model.save()
        advanceUntilIdle()
        assertEquals(listOf("Saved. Close and open DSOT to change the log."), messages)
        model.setLogFile(false)
        assertEquals("""{"log":{"file":null}}""", model.now.patch.toString())
    }

    @Test
    fun `automatic syncs are changed without a restart`() = test { model ->
        model.set(false, "network", "auto_sync_on_start")
        model.save()
        advanceUntilIdle()
        assertTrue(called("""patchConfigJson {"network":{"auto_sync_on_start":false}}"""))
        assertFalse(backend.isClosed)
    }

    @Test
    fun `dangling files are found and deleted`() = test { model ->
        model.deleteDangling()
        advanceUntilIdle()
        assertFalse("nothing was shown yet", called("deleteDanglingFiles"))
        model.findDangling()
        advanceUntilIdle()
        assertEquals("old/a.mp3", model.dangling.value?.files?.single()?.relativePath)
        assertFalse("only shown", called("deleteDanglingFiles"))
        model.deleteDangling()
        advanceUntilIdle()
        assertTrue(called("deleteDanglingFiles [old/a.mp3]"))
        assertEquals(listOf("Deleted 1 file, 2.0 KiB freed."), messages)
        assertNull(model.dangling.value)
        model.findDangling()
        advanceUntilIdle()
        assertEquals(0, model.dangling.value?.files?.size)
    }

    @Test
    fun `read-only storages are not mirrored to`() = test { model ->
        model.set(true, "storage", "local", "default", "auto_mirror")
        model.setMode("local", "default", "read_only")
        val volume = model.now.edited.section("storage", "local", "default")
        assertEquals("read_only", volume.text("mode"))
        assertFalse(volume.flag("auto_mirror"))
        model.set(true, "storage", "local", "default", "auto_mirror")
        model.setMode("local", "default", "managed")
        assertTrue(model.now.edited.flag("storage", "local", "default", "auto_mirror"))
    }

    @Test
    fun `the versions are shown`() = test { model ->
        watch(model.coreVersion)
        assertEquals("1.2.3", model.coreVersion.value.valueOrNull)
        assertEquals("DSOT v0.3.1 (build 4)", appVersion("0.3.1", 4))
    }

    @Test
    fun `the end of the log is shown`() = test { model ->
        model.showLog()
        advanceUntilIdle()
        assertEquals(emptyList<String>(), model.logLines.value)
        log.writeText((1..5000).joinToString("\n", postfix = "\n") { "line $it" })
        model.showLog()
        advanceUntilIdle()
        assertEquals(LOG_LINES, model.logLines.value?.size)
        assertEquals("line 5000", model.logLines.value?.last())
        model.clearLog()
        advanceUntilIdle()
        assertEquals(0, log.length())
    }

    @Test
    fun `failures to load can be tried again`() {
        backend.failure = FfiException.Unavailable("in use")
        test { model ->
            assertEquals(Load.Failed("in use"), model.state.value)
            backend.failure = null
            model.load()
            advanceUntilIdle()
            assertEquals("Fold", model.now.edited.text("device", "name"))
        }
    }
}
