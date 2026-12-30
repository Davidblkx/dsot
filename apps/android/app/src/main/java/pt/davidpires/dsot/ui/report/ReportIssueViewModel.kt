package pt.davidpires.dsot.ui.report

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.ffi.FfiCreateGitHubIssue
import pt.davidpires.dsot.ffi.FfiCreatedGitHubIssue
import pt.davidpires.dsot.ffi.FfiGitHubIssueKind
import pt.davidpires.dsot.ffi.FfiGitHubStatus
import pt.davidpires.dsot.ffi.FfiIssueContext
import pt.davidpires.dsot.ui.common.DsotViewModel
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.attempt
import pt.davidpires.dsot.ui.common.valueOrNull

data class Report(
    val title: String = "",
    val description: String = "",
    val kind: FfiGitHubIssueKind = FfiGitHubIssueKind.NONE,
    val attachLogs: Boolean = false,
    /** Why it could not be sent. */
    val error: String? = null,
    val created: FfiCreatedGitHubIssue? = null,
) {
    val canSend: Boolean get() = title.isNotBlank() && created == null
}

/** Lives longer than the dialog, so that a report is not lost if that is closed. */
class ReportIssueViewModel(repository: DsotRepository) : DsotViewModel(repository) {
    private val _report = MutableStateFlow(Report())

    /** Whether issues can be reported, and where. */
    val status: StateFlow<Load<FfiGitHubStatus>> = loaded { repository.read { githubStatus() } }
    val report: StateFlow<Report> = _report.asStateFlow()

    fun edit(change: (Report) -> Report) = _report.update(change)

    fun send(context: FfiIssueContext) = act {
        val report = _report.value.takeIf { it.canSend } ?: return@act
        // The log can be gone since it was chosen.
        val hasLog = status.value.valueOrNull?.logFileAvailable == true
        val request = FfiCreateGitHubIssue(
            title = report.title,
            description = report.description,
            kind = report.kind,
            context = context,
            attachLogs = report.attachLogs && hasLog,
        )
        edit { it.copy(error = null) }
        when (val sent = attempt { repository.read { createGithubIssue(request) } }) {
            is Load.Ready -> _report.value = Report(created = sent.value)
            is Load.Failed -> edit { it.copy(error = sent.message) }
            Load.Loading -> Unit
        }
    }

    /** Start again after an issue was created. Anything else is kept. */
    fun close() = edit { if (it.created != null) Report() else it.copy(error = null) }
}
