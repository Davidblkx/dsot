package pt.davidpires.dsot.ui.settings

import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import pt.davidpires.dsot.ui.common.Badge
import pt.davidpires.dsot.ui.common.Muted

/** Above settings of these [sections], which all devices share. */
@Composable
fun SyncedNote(overridden: List<String>, vararg sections: String) {
    Badge("Synced across devices", MaterialTheme.colorScheme.primary)
    Muted("Changes apply to all your paired devices.")
    val here = overridden.filter { key -> key.substringBefore('.') in sections }
    if (here.isNotEmpty()) {
        Muted(
            "This device ignores the synced value of ${here.joinToString()}, because an " +
                "environment variable sets it. Changing that here only affects your other devices.",
        )
    }
}
