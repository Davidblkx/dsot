package pt.davidpires.dsot.ui.settings

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType
import java.math.BigDecimal
import java.math.RoundingMode
import kotlinx.serialization.json.JsonPrimitive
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
        Speed(editor, "storage", "mirror_max_bytes_per_sec")
    }
}

@Composable
private fun Speed(editor: Editor, vararg path: String) {
    val current = editor.config.text(*path)
    var text by remember { mutableStateOf(megabytes(current)) }
    // Changed from outside, not by typing "1." on the way to "1.5".
    if (bytesPerSecond(text)?.toString() != current && bytesPerSecond(text) != null) {
        text = megabytes(current)
    }
    OutlinedTextField(
        text,
        { typed ->
            text = typed
            bytesPerSecond(typed)?.let { editor.model.set(JsonPrimitive(it), *path) }
        },
        Modifier.fillMaxWidth(),
        label = { Text("Speed limit for mirroring, in MB/s") },
        supportingText = { Text("For all files together. 0 for no limit.") },
        isError = bytesPerSecond(text) == null,
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
        singleLine = true,
    )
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
