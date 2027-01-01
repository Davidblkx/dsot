package pt.davidpires.dsot.ui.library

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import pt.davidpires.dsot.Services
import pt.davidpires.dsot.ffi.EditionCandidate
import pt.davidpires.dsot.ffi.MatchConfidence
import pt.davidpires.dsot.ffi.Track
import pt.davidpires.dsot.ffi.TrackMatch
import pt.davidpires.dsot.ffi.VirtualEditionPreview
import pt.davidpires.dsot.ui.common.Badge
import pt.davidpires.dsot.ui.common.CheckRow
import pt.davidpires.dsot.ui.common.EntryRow
import pt.davidpires.dsot.ui.common.FormDialog
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Wrapping
import pt.davidpires.dsot.ui.common.duration
import pt.davidpires.dsot.ui.common.plural
import pt.davidpires.dsot.ui.common.providerName

@Composable
fun VirtualEditionDialog(
    services: Services,
    source: String,
    onDismiss: () -> Unit,
    onCreated: (String) -> Unit,
) {
    val model = viewModel { VirtualEditionViewModel(services.repository) }
    val state by model.state.collectAsStateWithLifecycle()
    LaunchedEffect(model, source) { model.open(source) }
    val preview = state.preview
    FormDialog(
        "Create edition from catalog",
        "Create edition",
        onDismiss,
        onSubmit = { model.create(onCreated) },
        enabled = !state.isWorking && !preview?.matches.isNullOrEmpty(),
    ) {
        state.problem?.let { Text(it, color = MaterialTheme.colorScheme.error) }
        if (state.isWorking) LinearProgressIndicator()
        if (preview != null) Mapping(model, state, preview) else Candidates(model, state)
    }
}

@Composable
private fun Candidates(model: VirtualEditionViewModel, state: EditionState) {
    Muted(
        "Choose another release of this album, such as the original one. It gets its own track " +
            "list, and plays the files of this release.",
    )
    val report = state.report ?: return
    for (problem in report.problems) {
        Text(
            "${providerName(problem.item)} did not answer: ${problem.reason}",
            color = MaterialTheme.colorScheme.error,
        )
    }
    if (report.candidates.isEmpty()) Muted("The catalogs know no other release of this album.")
    for (candidate in report.candidates) {
        EntryRow("${candidate.releaseDate ?: "No date"}  ${candidate.title}", candidate.about()) {
            if (!candidate.inLibrary && !state.isWorking) model.preview(candidate)
        }
    }
}

private fun EditionCandidate.about(): String = listOfNotNull(
    "In the library".takeIf { inLibrary },
    country,
    trackCount?.let { plural(it, "track") },
    format,
    label,
    providerName(provider),
).joinToString(" · ")

@Composable
private fun Mapping(
    model: VirtualEditionViewModel,
    state: EditionState,
    preview: VirtualEditionPreview,
) {
    val edition = preview.edition
    Text(edition.title, style = MaterialTheme.typography.titleMedium)
    val about = with(edition) { listOfNotNull(releaseDate, country, format, label) }
    if (about.isNotEmpty()) Muted(about.joinToString(" · "))
    Muted("Choose what plays for each track. The files you have are used as they are, and nothing is copied.")
    val missing = state.chosen.count { it == null }
    if (missing > 0) {
        Text(
            "${plural(missing, "track")} of ${state.chosen.size} cannot be played.",
            color = MaterialTheme.colorScheme.error,
        )
    }
    // Several tracks can use the same recording.
    val recordings = preview.sourceTracks.distinctBy { it.recordingId }
    preview.matches.forEachIndexed { index, track ->
        TrackMapping(track, recordings, state.chosen.getOrNull(index)) { model.choose(index, it) }
    }
    CheckRow("Set as default edition for this album", state.asDefault, model::setDefault)
    TextButton(model::back, enabled = !state.isWorking) { Text("Back to the editions") }
}

@Composable
private fun TrackMapping(
    track: TrackMatch,
    recordings: List<Track>,
    chosen: String?,
    onChoose: (String?) -> Unit,
) {
    var isOpen by remember { mutableStateOf(false) }
    val scheme = MaterialTheme.colorScheme
    Column {
        Wrapping {
            Text("${track.discNumber}.${track.position} ${track.title}")
            when {
                chosen == null -> Badge("unmatched", scheme.error)
                chosen != track.suggestedRecordingId -> Badge("chosen by you")
                track.confidence == MatchConfidence.EXACT -> Badge("exact", scheme.primary)
                else -> Badge("likely", scheme.tertiary)
            }
        }
        Box {
            val current = recordings.find { it.recordingId == chosen }
            TextButton({ isOpen = true }) { Text("Plays ${current?.label() ?: "nothing"}") }
            DropdownMenu(isOpen, { isOpen = false }) {
                val choose = { id: String? ->
                    isOpen = false
                    onChoose(id)
                }
                DropdownMenuItem({ Text("Nothing") }, { choose(null) })
                for (own in recordings) {
                    DropdownMenuItem({ Text(own.label()) }, { choose(own.recordingId) })
                }
            }
        }
    }
}

private fun Track.label() = "$discNumber.$position $title (${duration(durationMs)})"
