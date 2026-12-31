package pt.davidpires.dsot.ui.catalog

import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.ImeAction
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import pt.davidpires.dsot.Services
import pt.davidpires.dsot.ffi.CatalogHit
import pt.davidpires.dsot.ffi.CatalogProvider
import pt.davidpires.dsot.ffi.CatalogSearchReport
import pt.davidpires.dsot.ui.common.Badge
import pt.davidpires.dsot.ui.common.Loaded
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Page
import pt.davidpires.dsot.ui.common.Screen
import pt.davidpires.dsot.ui.common.Section
import pt.davidpires.dsot.ui.common.Wrapping
import pt.davidpires.dsot.ui.common.plural
import pt.davidpires.dsot.ui.common.providerName
import pt.davidpires.dsot.ui.common.valueOrNull

@Composable
fun CatalogScreen(services: Services) {
    val model = viewModel { CatalogViewModel(services.repository) }
    val providers by model.providers.collectAsStateWithLifecycle()
    val report by model.report.collectAsStateWithLifecycle()
    Screen("Catalog", model.messages) {
        Page {
            SearchForm(model, providers.valueOrNull.orEmpty())
            report?.let { load -> Loaded(load, model::search) { Results(model, it) } }
        }
    }
}

@Composable
private fun SearchForm(model: CatalogViewModel, providers: List<CatalogProvider>) {
    val form by model.form.collectAsStateWithLifecycle()
    val busy by model.busy.collectAsStateWithLifecycle()
    val search = KeyboardActions(onSearch = { model.search() })
    val options = KeyboardOptions(imeAction = ImeAction.Search)
    OutlinedTextField(
        form.title,
        { text -> model.edit { it.copy(title = text) } },
        Modifier.fillMaxWidth(),
        label = { Text("Release") },
        keyboardOptions = options,
        keyboardActions = search,
        singleLine = true,
    )
    OutlinedTextField(
        form.artist,
        { text -> model.edit { it.copy(artist = text) } },
        Modifier.fillMaxWidth(),
        label = { Text("Artist (optional)") },
        keyboardOptions = options,
        keyboardActions = search,
        singleLine = true,
    )
    ProviderChips(providers, form.provider) { name -> model.edit { it.copy(provider = name) } }
    for (provider in providers) {
        provider.reason?.let { Muted("${providerName(provider.name)}: $it") }
    }
    Button(model::search, enabled = !busy && form.title.isNotBlank()) { Text("Search") }
}

/** `null` stands for all of them. */
@Composable
internal fun ProviderChips(
    providers: List<CatalogProvider>,
    selected: String?,
    onSelect: (String?) -> Unit,
) {
    Wrapping {
        FilterChip(selected == null, { onSelect(null) }, { Text("All") })
        for (provider in providers) {
            FilterChip(
                selected == provider.name,
                { onSelect(provider.name) },
                { Text(providerName(provider.name)) },
                enabled = provider.available,
            )
        }
    }
}

@Composable
private fun Results(model: CatalogViewModel, report: CatalogSearchReport) {
    val imported by model.imported.collectAsStateWithLifecycle()
    val busy by model.busy.collectAsStateWithLifecycle()
    for (problem in report.problems) {
        Text(
            "${providerName(problem.item)}: ${problem.reason}",
            color = MaterialTheme.colorScheme.error,
        )
    }
    if (report.results.isEmpty()) Muted("Nothing found.")
    for (hit in report.results) {
        HitCard(hit, hit.releaseRef in imported, busy) { model.import(hit) }
    }
}

@Composable
private fun HitCard(hit: CatalogHit, isImported: Boolean, busy: Boolean, onImport: () -> Unit) {
    Section(hit.title) {
        hit.artist?.let { Muted(it) }
        Wrapping {
            Badge(providerName(hit.provider), MaterialTheme.colorScheme.tertiary)
            hit.releaseDate?.let { Badge(it.take(4)) }
            hit.trackCount?.let { Badge(plural(it, "track")) }
        }
        OutlinedButton(onImport, enabled = !busy && !isImported) {
            Text(if (isImported) "Imported" else "Import")
        }
    }
}
