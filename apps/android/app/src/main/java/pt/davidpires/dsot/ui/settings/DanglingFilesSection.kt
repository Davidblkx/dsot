package pt.davidpires.dsot.ui.settings

import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import pt.davidpires.dsot.BuildConfig
import pt.davidpires.dsot.ffi.DanglingFilesReport
import pt.davidpires.dsot.ui.common.ConfirmButton
import pt.davidpires.dsot.ui.common.Mono
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Section
import pt.davidpires.dsot.ui.common.bytes
import pt.davidpires.dsot.ui.common.plural
import pt.davidpires.dsot.ui.common.valueOrNull

/** Long lists would be slow. */
private const val SHOWN_FILES = 100

@Composable
fun DanglingFilesSection(model: SettingsViewModel) {
    val found by model.dangling.collectAsStateWithLifecycle()
    val busy by model.busy.collectAsStateWithLifecycle()
    Section("Dangling files") {
        Muted(
            "Audio files in managed folders that are not in the library, such as those left " +
                "behind when this device joined another network. Files that were never scanned " +
                "are found too, so use Storage → Scan first to keep them.",
        )
        OutlinedButton({ model.findDangling() }, enabled = !busy) {
            Text("Check for dangling files")
        }
        found?.let { DanglingFiles(it, busy) { model.deleteDangling() } }
    }
}

@Composable
private fun DanglingFiles(found: DanglingFilesReport, busy: Boolean, onDelete: () -> Unit) {
    for (skipped in found.volumesSkipped) Muted("${skipped.item} was skipped: ${skipped.reason}")
    if (found.files.isEmpty()) return Text("No dangling files found.")
    val count = plural(found.files.size, "file")
    val size = bytes(found.totalBytes)
    Text("$count, $size in total")
    for (file in found.files.take(SHOWN_FILES)) {
        Mono("${file.volume}/${file.relativePath} (${bytes(file.sizeBytes)})")
    }
    val more = found.files.size - SHOWN_FILES
    if (more > 0) Muted("And $more more.")
    ConfirmButton(
        label = "Delete dangling files",
        title = "Delete $count?",
        text = "This frees $size on this device. The files cannot be restored.",
        onConfirm = onDelete,
        enabled = !busy,
    )
}

@Composable
fun AboutSection(model: SettingsViewModel) {
    val core by model.coreVersion.collectAsStateWithLifecycle()
    Section("About") {
        Text(appVersion(BuildConfig.VERSION_NAME, BuildConfig.VERSION_CODE))
        core.valueOrNull?.let { Muted("core v$it") }
    }
}

internal fun appVersion(name: String, code: Int) = "DSOT v$name (build $code)"
