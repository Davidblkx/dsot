package pt.davidpires.dsot.ui.storage

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import pt.davidpires.dsot.ffi.ImportReport
import pt.davidpires.dsot.ffi.OrganizeReport
import pt.davidpires.dsot.ui.common.CheckRow
import pt.davidpires.dsot.ui.common.Field
import pt.davidpires.dsot.ui.common.Heading
import pt.davidpires.dsot.ui.common.Mono
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Wrapping
import pt.davidpires.dsot.ui.common.plural

/** Dialogs with a list of every file would be slow. */
private const val SHOWN_MOVES = 100

@Composable
fun OrganizeDialog(model: StorageViewModel, state: Organizing, busy: Boolean) {
    AlertDialog(
        onDismissRequest = model::stopOrganizing,
        title = { Text("Organize ${state.volume}") },
        text = {
            Scrolling {
                Muted("Files are renamed after the library. Nothing is deleted.")
                CheckRow(
                    "Write the metadata of the library into the files",
                    state.writeTags,
                    model::setWriteTags,
                    enabled = !busy,
                )
                if (busy) LinearProgressIndicator(Modifier.fillMaxWidth())
                state.preview?.let { Plan(it) }
                state.done?.let { report ->
                    Heading("Renamed ${plural(report.moved, "file")}")
                    if (state.writeTags) Muted("${plural(report.tagged, "file")} with new tags.")
                    Problems(report.errors)
                }
            }
        },
        confirmButton = {
            if (state.done == null) {
                Button({ model.organize() }, enabled = !busy && state.preview != null) {
                    Text("Apply")
                }
            }
        },
        dismissButton = {
            TextButton(model::stopOrganizing) { Text(if (state.done == null) "Cancel" else "Close") }
        },
    )
}

@Composable
private fun Plan(report: OrganizeReport) {
    Heading(
        if (report.planned.isEmpty()) "All files have the right name"
        else "Would rename ${plural(report.planned.size, "file")}",
    )
    for (move in report.planned.take(SHOWN_MOVES)) Mono("${move.from}\n→ ${move.to}")
    val more = report.planned.size - SHOWN_MOVES
    if (more > 0) Muted("And $more more.")
    Problems(report.errors)
}

@Composable
fun ImportDialog(
    model: StorageViewModel,
    state: Importing,
    volumes: List<String>,
    busy: Boolean,
) {
    val isDone = state.report?.dryRun == false
    AlertDialog(
        onDismissRequest = { if (!busy) model.stopImporting() },
        title = { Text("Import ${state.folder.name}") },
        text = {
            Scrolling {
                if (!isDone) ImportOptions(model, state, volumes)
                if (busy) LinearProgressIndicator(Modifier.fillMaxWidth())
                state.report?.let { ImportResult(it) }
            }
        },
        confirmButton = {
            if (!isDone) Button({ model.import(dryRun = false) }, enabled = !busy) { Text("Import") }
        },
        dismissButton = {
            if (!isDone) {
                TextButton({ model.import(dryRun = true) }, enabled = !busy) { Text("Preview") }
            }
            TextButton(model::stopImporting, enabled = !busy) {
                Text(if (isDone) "Close" else "Cancel")
            }
        },
    )
}

@Composable
private fun ImportOptions(model: StorageViewModel, state: Importing, volumes: List<String>) {
    if (volumes.size > 1) {
        Wrapping {
            for (name in volumes) {
                val choose = { model.editImport { it.copy(volume = name) } }
                FilterChip(name == state.volume, choose, { Text(name) })
            }
        }
    }
    if (!state.asIs) {
        Field(
            "Release (optional)",
            state.releaseRef,
            { text -> model.editImport { it.copy(releaseRef = text) } },
            placeholder = "deezer:302127",
        )
    }
    CheckRow(
        "Write the metadata of the release into the copies",
        state.writeTags,
        { on -> model.editImport { it.copy(writeTags = on) } },
    )
    CheckRow(
        "Trust the tags of the files and do not ask any catalog",
        state.asIs,
        { on -> model.editImport { it.copy(asIs = on, releaseRef = "") } },
    )
}

@Composable
private fun ImportResult(report: ImportReport) {
    Heading(if (report.dryRun) "Would import" else "Imported")
    if (report.imported.isEmpty()) Muted("No album.")
    for (album in report.imported) {
        Text(listOfNotNull(album.title, album.artist).joinToString(" – "))
        val skipped = album.alreadyPresent
        val present = if (skipped > 0u) ", $skipped skipped as already there" else ""
        Muted(plural(album.fileCount, "file") + present)
    }
    if (report.inbox.isNotEmpty()) {
        Heading(if (report.dryRun) "Would go to the inbox" else "Waiting in the inbox")
        Problems(report.inbox)
    }
    Problems(report.errors)
}

@Composable
private fun Scrolling(content: @Composable () -> Unit) {
    Column(Modifier.verticalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp)) { content() }
}
