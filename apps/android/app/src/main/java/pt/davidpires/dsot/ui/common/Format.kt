package pt.davidpires.dsot.ui.common

import java.text.DateFormat
import java.util.Date
import java.util.Locale

fun duration(ms: ULong?): String {
    if (ms == null) return "–"
    val seconds = ((ms + 500u) / 1000u).toLong()
    val (hours, minutes) = seconds / 3600 to seconds / 60 % 60
    val rest = "%02d".format(Locale.ROOT, seconds % 60)
    return if (hours > 0) "$hours:%02d:$rest".format(Locale.ROOT, minutes) else "$minutes:$rest"
}

private val UNITS = listOf("B", "KiB", "MiB", "GiB", "TiB")

fun bytes(count: ULong): String {
    var rest = count.toDouble()
    var unit = 0
    while (rest >= 1024 && unit < UNITS.lastIndex) {
        rest /= 1024
        unit += 1
    }
    return if (unit == 0) "$count B" else "%.1f ${UNITS[unit]}".format(Locale.ROOT, rest)
}

fun plural(count: Int, noun: String, many: String = "${noun}s"): String =
    "$count ${if (count == 1) noun else many}"

fun plural(count: UInt, noun: String, many: String = "${noun}s"): String =
    plural(count.toInt(), noun, many)

fun moment(ms: Long?): String =
    if (ms == null) "never" else DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT).format(Date(ms))

fun providerName(name: String): String = when (name) {
    "deezer" -> "Deezer"
    "musicbrainz" -> "MusicBrainz"
    "discogs" -> "Discogs"
    else -> name
}

/** `null` for text without content, to leave out optional values. */
fun String.orNothing(): String? = trim().ifEmpty { null }
