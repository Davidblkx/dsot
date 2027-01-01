package pt.davidpires.dsot.ui.settings

import androidx.compose.runtime.Composable
import java.math.BigDecimal
import java.math.RoundingMode
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Section

private val MINUTE = BigDecimal(60)
private val MAX_MINUTES = BigDecimal(1_000_000)
private const val MAX_QUEUES = 100_000L

/** Which queues are kept. */
@Composable
fun PlaybackSection(editor: Editor, overridden: List<String>) {
    Section("Playback") {
        SyncedNote(overridden, "playback")
        Muted(
            "Every queue is kept, so that you can go on with it later. Starting a new one deletes " +
                "those that are not worth it, but never one that a device is using.",
        )
        editor.Converted(
            "Delete queues shorter than, in minutes",
            "playback",
            "queue_prune_min_duration_secs",
            hint = "0 to keep short queues.",
            show = ::minutes,
            parse = ::secondsOfMinutes,
        )
        editor.Number(
            "…if they also have at most so many tracks",
            "playback",
            "queue_prune_min_tracks",
            max = MAX_QUEUES,
            hint = "0 to keep short queues.",
        )
        editor.Number(
            "Most queues to keep",
            "playback",
            "queue_max_saved",
            max = MAX_QUEUES,
            hint = "The oldest ones are deleted. 0 for no limit.",
        )
    }
}

/** From seconds, as in the configuration. */
internal fun minutes(seconds: String): String =
    (seconds.toBigDecimalOrNull() ?: BigDecimal.ZERO)
        .divide(MINUTE, 2, RoundingMode.HALF_UP).stripTrailingZeros().toPlainString()

/** `null` if it is not a time. Some keyboards only have a comma. */
internal fun secondsOfMinutes(minutes: String): Long? =
    minutes.trim().replace(',', '.').toBigDecimalOrNull()
        ?.takeIf { it >= BigDecimal.ZERO && it <= MAX_MINUTES }
        ?.multiply(MINUTE)?.setScale(0, RoundingMode.HALF_UP)?.toLong()
