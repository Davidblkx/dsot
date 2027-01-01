package pt.davidpires.dsot.ui.settings

import android.content.Context
import android.content.Intent
import android.os.Build
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.core.content.FileProvider
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import java.io.File
import pt.davidpires.dsot.Services
import pt.davidpires.dsot.data.AppearanceStore
import pt.davidpires.dsot.data.ThemeMode
import pt.davidpires.dsot.data.text
import pt.davidpires.dsot.ui.common.Loaded
import pt.davidpires.dsot.ui.common.Mono
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Page
import pt.davidpires.dsot.ui.common.Screen
import pt.davidpires.dsot.ui.common.Section
import pt.davidpires.dsot.ui.common.Wrapping
import pt.davidpires.dsot.ui.common.valueOrNull

@Composable
fun SettingsScreen(services: Services) {
    val model = viewModel { SettingsViewModel(services.repository, services.log) }
    val state by model.state.collectAsStateWithLifecycle()
    val busy by model.busy.collectAsStateWithLifecycle()
    val hasChanges = state.valueOrNull?.hasChanges == true
    Screen(
        title = "Settings",
        messages = model.messages,
        actions = {
            if (hasChanges) {
                TextButton(model::discard, enabled = !busy) { Text("Discard") }
                Button({ model.save() }, enabled = !busy) { Text("Save") }
            }
        },
    ) {
        Loaded(state, model::load) { SettingsContent(it, model, services.appearance) }
    }
    LogDialog(model)
}

@Composable
private fun SettingsContent(
    state: SettingsState,
    model: SettingsViewModel,
    appearance: AppearanceStore,
) {
    val editor = Editor(state.edited, model)
    val overridden = state.saved.overridden
    Page {
        if (state.saved.warnings.isNotEmpty()) {
            Section("Problems in the configuration") {
                for (warning in state.saved.warnings) Muted(warning)
            }
        }
        AppearanceSection(appearance)
        DeviceSection(editor)
        NetworkSection(editor)
        PlaybackSection(editor, overridden)
        CatalogSection(editor, overridden)
        GitHubSection(editor, overridden)
        VolumesSection(editor, state.saved.config)
        DanglingFilesSection(model)
        AboutSection(model)
        UpdatesSection(model)
    }
}

@Composable
private fun AppearanceSection(store: AppearanceStore) {
    val appearance by store.appearance.collectAsStateWithLifecycle()
    Section("Appearance") {
        Wrapping {
            for (mode in ThemeMode.entries) {
                val choose = { store.set(appearance.copy(theme = mode)) }
                FilterChip(mode == appearance.theme, choose, { Text(mode.name) })
            }
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            SwitchRow("Use the colors of the wallpaper", appearance.dynamicColor) {
                store.set(appearance.copy(dynamicColor = it))
            }
        }
    }
}

@Composable
private fun DeviceSection(editor: Editor) {
    val context = LocalContext.current
    val model = editor.model
    val levels = listOf("error", "warn", "info", "debug", "trace").associateWith { it }
    Section("Device & logging") {
        editor.TextSetting("Device name", "device", "name", hint = "What your other devices call this one.")
        editor.Choice("Log level", levels, "log", "level")
        SwitchRow(
            "Write the log to a file",
            editor.config.text("log", "file").isNotEmpty(),
            "It is always in the system log as well.",
        ) { model.setLogFile(it) }
        Wrapping {
            TextButton({ model.showLog() }) { Text("View log") }
            TextButton({ context.shareLog(model.log) }, enabled = model.log.exists()) {
                Text("Share log")
            }
        }
    }
}

private fun Context.shareLog(log: File) {
    val uri = FileProvider.getUriForFile(this, "$packageName.files", log)
    val send = Intent(Intent.ACTION_SEND)
        .setType("text/plain")
        .putExtra(Intent.EXTRA_STREAM, uri)
        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    startActivity(Intent.createChooser(send, "Share log"))
}

@Composable
private fun LogDialog(model: SettingsViewModel) {
    val lines by model.logLines.collectAsStateWithLifecycle()
    val shown = lines ?: return
    AlertDialog(
        onDismissRequest = model::hideLog,
        title = { Text("Log") },
        text = {
            val end = rememberScrollState(Int.MAX_VALUE)
            Column(Modifier.verticalScroll(end).horizontalScroll(rememberScrollState())) {
                if (shown.isEmpty()) Muted("The log file is empty.")
                Mono(shown.joinToString("\n"))
            }
        },
        confirmButton = { TextButton(model::hideLog) { Text("Close") } },
        dismissButton = { TextButton({ model.clearLog() }) { Text("Clear") } },
    )
}
