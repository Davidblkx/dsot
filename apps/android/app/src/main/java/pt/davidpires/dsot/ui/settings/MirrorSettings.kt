package pt.davidpires.dsot.ui.settings

import androidx.compose.runtime.Composable
import java.math.BigDecimal
import java.math.RoundingMode
import pt.davidpires.dsot.data.flag
import pt.davidpires.dsot.data.text
import pt.davidpires.dsot.ui.common.Section

private const val MAX_CONCURRENT = 8L
private val MEGABYTE = BigDecimal(1_000_000)
private val MAX_MEGABYTES = BigDecimal(100_000)

/** Read-only storages are never added to. */
@Composable
fun AutoMirrorToggle(editor: Editor, kind: String, name: String) {
    val isManaged = editor.config.text("storage", kind, name, "mode") == "managed"
    SwitchRow(
        "Mirror the whole library here",
        editor.config.flag("storage", kind, name, "auto_mirror"),
        if (isManaged) "Copies every file of all your devices, while DSOT is open."
        else "Only managed storages can be mirrored to.",
        enabled = isManaged,
    ) { editor.model.set(it, "storage", kind, name, "auto_mirror") }
}

@Composable
fun MirrorSettings(editor: Editor) {
    Section("Mirroring") {
        editor.Number(
            "Files to mirror at the same time",
            "storage",
            "mirror_max_concurrent",
            min = 1,
            max = MAX_CONCURRENT,
        )
        editor.Converted(
            "Speed limit for mirroring, in MB/s",
            "storage",
            "mirror_max_bytes_per_sec",
            hint = "For all files together. 0 for no limit.",
            show = ::megabytes,
            parse = ::bytesPerSecond,
        )
    }
}

/** From bytes, as in the configuration. */
internal fun megabytes(bytes: String): String =
    (bytes.toBigDecimalOrNull() ?: BigDecimal.ZERO)
        .divide(MEGABYTE).stripTrailingZeros().toPlainString()

/** `null` if it is not a speed. Some keyboards only have a comma. */
internal fun bytesPerSecond(megabytes: String): Long? =
    megabytes.trim().replace(',', '.').toBigDecimalOrNull()
        ?.takeIf { it >= BigDecimal.ZERO && it <= MAX_MEGABYTES }
        ?.multiply(MEGABYTE)?.setScale(0, RoundingMode.HALF_UP)?.toLong()
