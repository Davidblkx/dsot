package pt.davidpires.dsot.ui.settings

import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import pt.davidpires.dsot.BuildConfig
import pt.davidpires.dsot.data.Update
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Section
import pt.davidpires.dsot.ui.report.openInBrowser

private const val NOTES_LINES = 8

@Composable
fun UpdatesSection(model: SettingsViewModel) {
    val update by model.update.collectAsStateWithLifecycle()
    val isChecking = update == Load.Loading
    Section("Updates") {
        Muted("v${BuildConfig.VERSION_NAME} is installed.")
        OutlinedButton({ model.checkForUpdates(BuildConfig.VERSION_NAME) }, enabled = !isChecking) {
            Text(if (isChecking) "Checking…" else "Check for updates")
        }
        UpdateResult(update)
    }
}

@Composable
internal fun UpdateResult(update: Load<Update?>?) {
    when (update) {
        null, Load.Loading -> {}
        is Load.Failed -> Text(update.message, color = MaterialTheme.colorScheme.error)
        is Load.Ready -> update.value?.let { NewVersion(it) } ?: Text("Up to date")
    }
}

@Composable
private fun NewVersion(update: Update) {
    val context = LocalContext.current
    Text("Update available: v${update.version}")
    if (update.notes.isNotEmpty()) {
        Text(
            update.notes,
            style = MaterialTheme.typography.bodyMedium,
            maxLines = NOTES_LINES,
            overflow = TextOverflow.Ellipsis,
        )
    }
    Button({ context.openInBrowser(update.url) }) { Text("Open GitHub release") }
}
