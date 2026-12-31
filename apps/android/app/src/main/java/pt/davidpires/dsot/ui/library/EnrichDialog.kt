package pt.davidpires.dsot.ui.library

import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import pt.davidpires.dsot.Services
import pt.davidpires.dsot.ffi.CatalogArtistSearchReport
import pt.davidpires.dsot.ui.catalog.ProviderChips
import pt.davidpires.dsot.ui.common.CheckRow
import pt.davidpires.dsot.ui.common.EntryRow
import pt.davidpires.dsot.ui.common.Field
import pt.davidpires.dsot.ui.common.FormDialog
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.providerName
import pt.davidpires.dsot.ui.common.valueOrNull

@Composable
fun EnrichDialog(services: Services, id: String, onDismiss: () -> Unit) {
    val model = viewModel { EnrichViewModel(services.repository) }
    val state by model.state.collectAsStateWithLifecycle()
    LaunchedEffect(model, id) { model.open(id) }
    val isComparing = state.found != null
    FormDialog(
        "Enrich from catalog",
        if (isComparing) "Apply" else "Search",
        onDismiss,
        onSubmit = { if (isComparing) model.apply(onDismiss) else model.search() },
        enabled = !state.isWorking && (isComparing || state.query.isNotBlank()),
    ) {
        state.problem?.let { Text(it, color = MaterialTheme.colorScheme.error) }
        if (state.isWorking) LinearProgressIndicator()
        if (isComparing) Comparison(model, state) else Search(model, state)
    }
}

@Composable
private fun Search(model: EnrichViewModel, state: EnrichState) {
    val providers by model.providers.collectAsStateWithLifecycle()
    Field("Artist", state.query, model::setQuery)
    ProviderChips(providers.valueOrNull.orEmpty(), state.provider, model::setProvider)
    state.report?.let { Hits(model, it, !state.isWorking) }
}

@Composable
private fun Hits(model: EnrichViewModel, report: CatalogArtistSearchReport, enabled: Boolean) {
    for (problem in report.problems) {
        Text(
            "${providerName(problem.item)} did not answer: ${problem.reason}",
            color = MaterialTheme.colorScheme.error,
        )
    }
    if (report.results.isEmpty()) Muted("No catalog knows this artist.")
    for (hit in report.results) {
        val about = listOfNotNull(providerName(hit.provider), hit.disambiguation)
        EntryRow(hit.name, about.joinToString(" · ")) { if (enabled) model.compare(hit) }
    }
}

@Composable
private fun Comparison(model: EnrichViewModel, state: EnrichState) {
    val provider = providerName(state.found?.provider.orEmpty())
    Muted("Ticked values are taken from $provider. Those that would replace something are not ticked.")
    for ((field, value, replaces) in state.suggestions) {
        val about = if (replaces == null) "" else " (replaces $replaces)"
        CheckRow("${field.label}: $value$about", field in state.chosen, { model.choose(field, it) })
    }
    TextButton(model::back, enabled = !state.isWorking) { Text("Back to the results") }
}
