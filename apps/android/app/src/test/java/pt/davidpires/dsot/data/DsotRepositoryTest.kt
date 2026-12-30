package pt.davidpires.dsot.data

import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import pt.davidpires.dsot.FakeDsotBackend
import pt.davidpires.dsot.ffi.FfiException
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.attempt

class DsotRepositoryTest {
    private val backends = mutableListOf<FakeDsotBackend>()
    private var failure: Exception? = null

    private fun TestScope.repository() = DsotRepository(StandardTestDispatcher(testScheduler)) {
        failure?.let { throw it }
        FakeDsotBackend().also { backends += it }
    }

    @Test
    fun `the library is opened by the first call, and again after a failure`() = runTest {
        val repository = repository()
        assertTrue(backends.isEmpty())
        failure = FfiException.Unavailable("in use")
        assertEquals(Load.Failed("in use"), attempt { repository.read { listArtists() } })
        failure = null
        repository.read { listArtists() }
        repository.read { listArtists() }
        assertEquals(1, backends.size)
    }

    @Test
    fun `only writes are announced, even if they fail`() = runTest {
        val repository = repository()
        repository.read { listArtists() }
        assertEquals(0, repository.changes.value)
        repository.write { startNetwork() }
        assertEquals(1, repository.changes.value)
        backends.single().failure = FfiException.Internal("disk full")
        attempt { repository.write { startNetwork() } }
        assertEquals(2, repository.changes.value)
    }

    @Test
    fun `restarting closes the old library first`() = runTest {
        val repository = repository()
        repository.read { listArtists() }
        repository.restart()
        assertEquals(listOf(true, false), backends.map { it.isClosed })
        assertTrue("nothing keeps running", "stopNetwork" in backends[0].calls)
        assertSame(backends[1], repository.read { this })
        assertEquals(1, repository.changes.value)
    }

    @Test
    fun `names of picked files cannot lead to another folder`() {
        assertEquals("a_b", safeName("a/b"))
        assertEquals("_", safeName(".."))
        assertEquals("01 Canada.flac", safeName("01 Canada.flac"))
        assertFalse(safeName("..\\x\u0000").contains(Regex("[\\\\\u0000]")))
    }

    @Test
    fun `the first configuration names the folder for music`() {
        val text = initialConfig("/storage/a \"b\"/Music")
        assertTrue(text, text.contains("[storage.local.default]\npath = \"/storage/a \\\"b\\\"/Music\"\n"))
    }
}
