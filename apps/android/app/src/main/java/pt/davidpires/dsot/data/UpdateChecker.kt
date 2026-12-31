package pt.davidpires.dsot.data

import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull

private const val RELEASES = "https://github.com/Davidblkx/dsot/releases"
private const val TIMEOUT_MS = 10_000

/** A version that is newer than the installed one. */
data class Update(val version: String, val notes: String) {
    val url: String get() = "$RELEASES/tag/v$version"
}

/** A version as in semver.org, without what follows a `+`. */
data class SemVer(val numbers: List<Int>, val preRelease: List<String>) : Comparable<SemVer> {
    override fun compareTo(other: SemVer): Int {
        numbers.zip(other.numbers).forEach { (a, b) -> if (a != b) return a.compareTo(b) }
        // 1.0.0-rc.1 comes before 1.0.0.
        if (preRelease.isEmpty() || other.preRelease.isEmpty()) {
            return other.preRelease.size.compareTo(preRelease.size)
        }
        preRelease.zip(other.preRelease).forEach { (a, b) -> if (a != b) return comparePart(a, b) }
        return preRelease.size.compareTo(other.preRelease.size)
    }

    override fun toString() =
        numbers.joinToString(".") + preRelease.joinToString(".").let { if (it.isEmpty()) "" else "-$it" }

    companion object {
        private val FORMAT = Regex("""v?(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?(?:\+[0-9A-Za-z.-]+)?""")

        fun parse(text: String): SemVer? {
            val parts = FORMAT.matchEntire(text.trim())?.groupValues ?: return null
            val numbers = parts.subList(1, 4).map { it.toIntOrNull() ?: return null }
            return SemVer(numbers, parts[4].split('.').filter(String::isNotEmpty))
        }

        /** Numbers come before words, and 9 before 10. */
        private fun comparePart(a: String, b: String): Int {
            val (first, second) = a.toIntOrNull() to b.toIntOrNull()
            return when {
                first != null && second != null -> first.compareTo(second)
                first != null -> -1
                second != null -> 1
                else -> a.compareTo(b)
            }
        }
    }
}

/** Looks for new versions where the desktop app does. Nothing is downloaded or installed. */
class UpdateChecker(private val fetch: () -> String = ::fetchLatest) {
    /** The latest version, or `null` if it is [installed] already. Blocks. */
    fun check(installed: String): Update? {
        val text = try {
            fetch()
        } catch (e: IOException) {
            throw IOException("Could not look for updates: ${e.message ?: e}", e)
        }
        val latest = parse(text) ?: throw IOException("The answer about the latest version is not valid.")
        val current = SemVer.parse(installed) ?: return latest
        return latest.takeIf { SemVer.parse(it.version)!! > current }
    }

    private fun parse(text: String): Update? {
        val root = runCatching { Json.parseToJsonElement(text) }.getOrNull() as? JsonObject
        val value = { key: String -> (root?.get(key) as? JsonPrimitive)?.contentOrNull }
        val version = value("version")?.let(SemVer::parse) ?: return null
        return Update(version.toString(), value("notes").orEmpty().trim())
    }
}

private fun fetchLatest(): String {
    val connection = URL("$RELEASES/latest/download/latest.json").openConnection() as HttpURLConnection
    connection.connectTimeout = TIMEOUT_MS
    connection.readTimeout = TIMEOUT_MS
    try {
        val status = connection.responseCode
        if (status != HttpURLConnection.HTTP_OK) throw IOException("GitHub answered with HTTP $status")
        return connection.inputStream.bufferedReader().use { it.readText() }
    } finally {
        connection.disconnect()
    }
}
