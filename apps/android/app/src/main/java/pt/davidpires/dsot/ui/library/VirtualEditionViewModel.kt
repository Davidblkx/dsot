package pt.davidpires.dsot.ui.library

import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.ffi.EditionCandidate
import pt.davidpires.dsot.ffi.EditionCandidatesReport
import pt.davidpires.dsot.ffi.VirtualEditionPreview
import pt.davidpires.dsot.ffi.VirtualTrackInput
import pt.davidpires.dsot.ui.common.DsotViewModel
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.attempt

data class EditionState(
    /** The release that has the files. */
    val source: String? = null,
    val report: EditionCandidatesReport? = null,
    val preview: VirtualEditionPreview? = null,
    /** The recording of each track of the preview, if there is one. */
    val chosen: List<String?> = emptyList(),
    val asDefault: Boolean = true,
    val isWorking: Boolean = false,
    val problem: String? = null,
)

/** Creates another edition of an album from a catalog, played from the files of a release. */
class VirtualEditionViewModel(repository: DsotRepository) : DsotViewModel(repository) {
    private val _state = MutableStateFlow(EditionState())
    private var job: Job? = null

    val state: StateFlow<EditionState> = _state.asStateFlow()

    /** Start over with a release, and look for others of its album. */
    fun open(source: String) {
        _state.value = EditionState(source)
        work {
            val report = repository.read { editionCandidates(source) }
            _state.update { it.copy(report = report) }
        }
    }

    /** See which track would play what. */
    fun preview(candidate: EditionCandidate) {
        val source = _state.value.source ?: return
        work {
            val preview = repository.read {
                previewVirtualEdition(source, candidate.provider, candidate.externalId)
            }
            _state.update {
                it.copy(preview = preview, chosen = preview.matches.map { it.suggestedRecordingId })
            }
        }
    }

    fun back() = _state.update { it.copy(preview = null, problem = null) }

    fun choose(index: Int, recordingId: String?) = _state.update { old ->
        old.copy(chosen = old.chosen.mapIndexed { i, id -> if (i == index) recordingId else id })
    }

    fun setDefault(isDefault: Boolean) = _state.update { it.copy(asDefault = isDefault) }

    fun create(onCreated: (String) -> Unit) {
        val state = _state.value
        val (source, preview) = (state.source ?: return) to (state.preview ?: return)
        val tracks = preview.matches.zip(state.chosen) { track, recording ->
            VirtualTrackInput(track.discNumber, track.position, track.title, recording, track.durationMs)
        }
        work {
            val created = repository.write {
                createVirtualEdition(source, preview.edition, tracks, state.asDefault)
            }
            onCreated(created.release.id)
        }
    }

    /** Catalogs can be slow, so the latest wish replaces the one before. */
    private fun work(action: suspend () -> Unit) {
        job?.cancel()
        _state.update { it.copy(isWorking = true, problem = null) }
        job = viewModelScope.launch {
            val problem = (attempt(action) as? Load.Failed)?.message
            _state.update { it.copy(isWorking = false, problem = problem) }
        }
    }
}
