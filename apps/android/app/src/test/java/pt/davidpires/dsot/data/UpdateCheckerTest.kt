package pt.davidpires.dsot.data

import java.io.IOException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class UpdateCheckerTest {
    private fun version(text: String) = checkNotNull(SemVer.parse(text)) { text }

    private fun latest(json: String) = UpdateChecker { json }

    @Test
    fun `versions are ordered by their numbers and not as text`() {
        val ordered = listOf(
            "0.5.0", "0.6.0", "0.9.0", "0.10.0", "1.0.0-alpha", "1.0.0-alpha.1", "1.0.0-rc.9",
            "1.0.0-rc.10", "1.0.0", "1.0.1",
        )
        for ((lower, higher) in ordered.zipWithNext()) {
            assertTrue("$lower < $higher", version(lower) < version(higher))
            assertTrue("$higher > $lower", version(higher) > version(lower))
        }
        assertEquals(0, version("0.5.0").compareTo(version("v0.5.0+build.7")))
    }

    @Test
    fun `other text is no version`() {
        for (text in listOf("", "1.2", "latest", "1.2.3.4", "1.2.x", "99999999999.0.0", "1.0.0/../x")) {
            assertNull(text, SemVer.parse(text))
        }
    }

    @Test
    fun `a newer version is offered with its notes and page`() {
        val json = """{"version":"v0.6.0","notes":" Fixes\n","pub_date":"2026-01-01","platforms":{}}"""
        val update = latest(json).check("0.5.0")
        assertEquals(Update("0.6.0", "Fixes"), update)
        assertEquals("https://github.com/Davidblkx/dsot/releases/tag/v0.6.0", update?.url)
    }

    @Test
    fun `the same or an older version is no update`() {
        assertNull(latest("""{"version":"0.5.0"}""").check("0.5.0"))
        assertNull(latest("""{"version":"0.5.0"}""").check("0.10.0"))
    }

    @Test
    fun `a failure says what went wrong`() {
        val offline = UpdateChecker { throw IOException("no internet") }
        val error = assertThrows(IOException::class.java) { offline.check("0.5.0") }
        assertEquals("Could not look for updates: no internet", error.message)
        for (answer in listOf("<html>", "[]", "{}", """{"version":{}}""", """{"version":"new"}""")) {
            assertThrows(answer, IOException::class.java) { latest(answer).check("0.5.0") }
        }
    }
}
