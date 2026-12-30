package pt.davidpires.dsot.ui.storage

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.material3.Button
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import pt.davidpires.dsot.Services
import pt.davidpires.dsot.ffi.CacheStats
import pt.davidpires.dsot.ffi.Problem
import pt.davidpires.dsot.ffi.ScanReport
import pt.davidpires.dsot.ffi.StorageStatus
import pt.davidpires.dsot.ui.common.Badge
import pt.davidpires.dsot.ui.common.Loaded
import pt.davidpires.dsot.ui.common.Mono
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Page
import pt.davidpires.dsot.ui.common.Screen
import pt.davidpires.dsot.ui.common.Section
import pt.davidpires.dsot.ui.common.Wrapping
import pt.davidpires.dsot.ui.common.bytes
import pt.davidpires.dsot.ui.common.plural
import pt.davidpires.dsot.ui.theme.LocalPalette

private val KINDS = mapOf(
    "local" to "Folder",
    "s3" to "S3 bucket",
    "cache" to "Downloads",
    "peers" to "Paired devices",
)

@Composable
fun StorageScreen(services: Services) {
    val model = viewModel { StorageViewModel(services.repository, services.copier) }
    val storages by model.storages.collectAsStateWithLifecycle()
    val scanned by model.scanned.collectAsStateWithLifecycle()
    val organizing by model.organizing.collectAsStateWithLifecycle()
    val importing by model.importing.collectAsStateWithLifecycle()
    val busy by model.busy.collectAsStateWithLifecycle()
    Screen("Storage", model.messages) {
        Loaded(storages, model::retry) { loaded ->
            Page {
                if (busy) LinearProgressIndicator(Modifier.fillMaxWidth())
                ImportSection(loaded.managed, busy) { uri, volume -> model.pick(uri, volume) }
                Button({ model.scan() }, enabled = !busy) { Text("Scan all") }
                scanned?.let { ScanResult(it) }
                for (storage in loaded.all) Volume(model, storage, busy)
                MirrorSection(model)
                Downloads(loaded.cache, busy) { model.prune() }
            }
            importing?.let { ImportDialog(model, it, loaded.managed, busy) }
        }
    }
    organizing?.let { OrganizeDialog(model, it, busy) }
}

@Composable
private fun ImportSection(
    volumes: List<String>,
    busy: Boolean,
    onPick: (android.net.Uri, volume: String) -> Unit,
) {
    val volume = volumes.firstOrNull()
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) {
        if (it != null && volume != null) onPick(it, volume)
    }
    Section("Import folder") {
        Muted(
            "Android only lets DSOT read a folder that you choose. Its music is copied into the " +
                "folder of the app, and the original stays as it is. You can also copy music to " +
                "the folder of a volume below, for example over USB, and scan it.",
        )
        OutlinedButton({ picker.launch(null) }, enabled = !busy && volume != null) {
            Text("Choose folder")
        }
        if (volume == null) Muted("There is no managed volume to import into.")
    }
}

@Composable
private fun ScanResult(report: ScanReport) {
    val where = report.volumesScanned.joinToString().ifEmpty { "no folder" }
    Section("Scanned ${plural(report.scanned, "file")} in $where") {
        Text("${report.added} new, ${report.updated} changed, ${report.pruned} gone.")
        if (report.inboxQueued > 0u) {
            Text(plural(report.inboxQueued, "new inbox entry", "new inbox entries"))
        }
        Problems(report.volumesSkipped + report.errors)
    }
}

@Composable
fun Problems(problems: List<Problem>) {
    for (problem in problems) Muted("${problem.item}: ${problem.reason}")
}

@Composable
private fun Volume(model: StorageViewModel, storage: StorageStatus, busy: Boolean) {
    val palette = LocalPalette.current
    Section(storage.name.removePrefix("_")) {
        Wrapping {
            if (storage.unavailable == null) Badge("available", palette.success)
            else Badge("unavailable", palette.error)
            Badge(KINDS[storage.kind] ?: storage.kind)
            Badge(if (storage.managed) "managed" else "read-only")
            Badge("priority ${storage.priority}")
            if (storage.noMetadata) Badge("tags protected", palette.info)
            if (storage.autoMirror) Badge("auto-mirror", palette.info)
        }
        storage.unavailable?.let { Muted(it) }
        storage.location?.let { Mono(it) }
        storage.fileCount?.let { Muted(plural(it, "file")) }
        storage.mirrorPending?.takeIf { it > 0u }?.let { Muted("$it still to mirror") }
        if (storage.kind != "local") return@Section
        Wrapping {
            TextButton({ model.scan(storage.name) }, enabled = !busy) { Text("Scan") }
            if (storage.managed) {
                TextButton({ model.startOrganizing(storage.name) }, enabled = !busy) {
                    Text("Organize…")
                }
            }
        }
    }
}

@Composable
private fun Downloads(cache: CacheStats, busy: Boolean, onPrune: () -> Unit) {
    Section("Downloads") {
        Muted(
            "${plural(cache.files, "file")} of other devices, ${bytes(cache.bytes)} of " +
                "${bytes(cache.maxBytes)}. ${bytes(cache.pinnedBytes)} are kept for offline use.",
        )
        OutlinedButton(onPrune, enabled = !busy) { Text("Free up space") }
    }
}
