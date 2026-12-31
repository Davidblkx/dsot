package pt.davidpires.dsot.ui.report

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.os.Build
import android.widget.Toast
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import kotlin.math.roundToInt
import pt.davidpires.dsot.Services
import pt.davidpires.dsot.ffi.FfiGitHubIssueKind
import pt.davidpires.dsot.ffi.FfiGitHubStatus
import pt.davidpires.dsot.ffi.FfiIssueContext
import pt.davidpires.dsot.ui.common.CheckRow
import pt.davidpires.dsot.ui.common.Field
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Wrapping
import pt.davidpires.dsot.ui.common.valueOrNull

private const val MAX_TITLE = 256
private const val MAX_DESCRIPTION = 50_000
private val KINDS = mapOf(
    FfiGitHubIssueKind.NONE to "None",
    FfiGitHubIssueKind.BUG to "Bug",
    FfiGitHubIssueKind.ENHANCEMENT to "Feature request",
)

/** [screen] is what was open when something went wrong. */
@Composable
fun ReportIssueDialog(
    services: Services,
    screen: String,
    openSettings: () -> Unit,
    onDismiss: () -> Unit,
) {
    val model = viewModel { ReportIssueViewModel(services.repository) }
    val load by model.status.collectAsStateWithLifecycle()
    val report by model.report.collectAsStateWithLifecycle()
    val busy by model.busy.collectAsStateWithLifecycle()
    val where = issueContext(screen)
    val context = LocalContext.current
    val status = load.valueOrNull
    val close = {
        model.close()
        onDismiss()
    }
    AlertDialog(
        onDismissRequest = { if (!busy) close() },
        title = { Text("Report an issue") },
        text = {
            Column(
                Modifier.widthIn(max = 560.dp).verticalScroll(rememberScrollState()),
                Arrangement.spacedBy(8.dp),
            ) {
                (load as? Load.Failed)?.let { Problem(it.message) }
                val created = report.created
                when {
                    created != null -> Text("Issue #${created.number} was created.")
                    status == null -> if (load == Load.Loading) Progress()
                    !status.configured -> SetupHint(status.repo)
                    else -> ReportForm(model, report, status, where)
                }
                if (busy) Progress()
            }
        },
        confirmButton = {
            val created = report.created
            when {
                created != null -> Button({ context.openInBrowser(created.htmlUrl) }) {
                    Text("Open on GitHub")
                }
                load is Load.Failed -> Button(model::retry) { Text("Try again") }
                status?.configured == false -> Button({ close(); openSettings() }) {
                    Text("Open settings")
                }
                status != null -> Button({ model.send(where) }, enabled = !busy && report.canSend) {
                    Text("Create issue")
                }
            }
        },
        dismissButton = {
            TextButton(close, enabled = !busy) {
                Text(if (report.created != null) "Done" else "Close")
            }
        },
    )
}

@Composable
internal fun ReportForm(
    model: ReportIssueViewModel,
    report: Report,
    status: FfiGitHubStatus,
    where: FfiIssueContext,
) {
    Field(
        "Title",
        report.title,
        { text -> model.edit { it.copy(title = text.take(MAX_TITLE)) } },
    )
    Wrapping {
        for ((kind, label) in KINDS) {
            val choose = { model.edit { it.copy(kind = kind) } }
            FilterChip(kind == report.kind, choose, { Text(label) })
        }
    }
    Field(
        "Description",
        report.description,
        { text -> model.edit { it.copy(description = text.take(MAX_DESCRIPTION)) } },
        placeholder = "What happened, and what did you expect?",
        lines = 5,
    )
    if (status.logFileAvailable) {
        CheckRow(
            "Attach recent logs. Tokens and passwords are removed, but names of files, folders " +
                "and devices are not.",
            report.attachLogs,
            { on -> model.edit { it.copy(attachLogs = on) } },
        )
    }
    val about = listOfNotNull(where.screen, where.viewport, where.clientInfo).joinToString(" · ")
    Muted("Goes to ${status.repo}, with the version of DSOT and: $about")
    Muted("In a public repository, everybody can read the report.")
    report.error?.let { Problem(it) }
}

@Composable
private fun SetupHint(repo: String) {
    Text(
        "Reports become issues in the GitHub repository $repo. That needs a fine-grained " +
            "personal access token for it, with the permission Issues: Read and write.",
    )
    Muted("Enter it in the settings, under GitHub.")
}

@Composable
private fun Problem(message: String) = Text(message, color = MaterialTheme.colorScheme.error)

@Composable
private fun Progress() = LinearProgressIndicator(Modifier.fillMaxWidth())

@Composable
internal fun issueContext(screen: String): FfiIssueContext {
    val size = LocalWindowInfo.current.containerSize
    val density = LocalDensity.current.density
    val (width, height) = listOf(size.width, size.height).map { (it / density).roundToInt() }
    return FfiIssueContext(
        platform = "android",
        screen = screen,
        viewport = "${width}x$height dp",
        clientInfo = "Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT}), " +
            "${Build.MANUFACTURER} ${Build.MODEL}",
    )
}

internal fun Context.openInBrowser(url: String) {
    try {
        startActivity(Intent(Intent.ACTION_VIEW, url.toUri()))
    } catch (_: ActivityNotFoundException) {
        Toast.makeText(this, "No browser to open $url", Toast.LENGTH_LONG).show()
    }
}
