package pt.davidpires.dsot.ui.library

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.selection.selectable
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import pt.davidpires.dsot.Services
import pt.davidpires.dsot.ffi.ArtistSummary
import pt.davidpires.dsot.ffi.DuplicateArtistGroup
import pt.davidpires.dsot.ui.common.CheckRow
import pt.davidpires.dsot.ui.common.Field
import pt.davidpires.dsot.ui.common.FormDialog
import pt.davidpires.dsot.ui.common.Heading
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Screen
import pt.davidpires.dsot.ui.common.Section
import pt.davidpires.dsot.ui.common.plural
import pt.davidpires.dsot.ui.common.valueOrNull
import pt.davidpires.dsot.ui.theme.DsotIcons

@Composable
fun MergeScreen(
    services: Services,
    enrich: (String) -> Unit,
    onMerged: (targetId: String, sourceIds: List<String>) -> Unit,
    close: () -> Unit,
) {
    val model = viewModel { MergeViewModel(services.repository) }
    val review by model.review.collectAsStateWithLifecycle()
    BackHandler(onBack = close)
    Screen(
        title = "Merge & enrich",
        messages = model.messages,
        actions = { IconButton(close) { Icon(DsotIcons.Close, "Back to the library") } },
    ) {
        MergeContent(model, enrich)
    }
    review?.let { ReviewDialog(model, it, onMerged) }
}

@Composable
private fun MergeContent(model: MergeViewModel, enrich: (String) -> Unit) {
    val groups by model.groups.collectAsStateWithLifecycle()
    val artists by model.artists.collectAsStateWithLifecycle()
    val filter by model.filter.collectAsStateWithLifecycle()
    val selected by model.selected.collectAsStateWithLifecycle()
    val busy by model.busy.collectAsStateWithLifecycle()
    val all = artists.valueOrNull.orEmpty()
    val chosen = all.filter { it.id in selected }
    val shown = all.filter { filter.trim().lowercase() in "${it.name} ${it.sortName.orEmpty()}".lowercase() }
    LazyColumn(
        Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        item { Heading("Suggested duplicates") }
        item { Problem(groups, model::retry) }
        if (groups.valueOrNull?.isEmpty() == true) item { Muted("No artists look like the same one.") }
        items(groups.valueOrNull.orEmpty(), { "group ${it.key} ${it.artists.first().id}" }) { group ->
            Suggestion(group, !busy) { model.review(group.artists) }
        }
        item { Heading("All artists", Modifier.padding(top = 16.dp)) }
        item { Problem(artists, model::retry) }
        item { Field("Filter", filter, model::setFilter) }
        item {
            Button({ model.review(chosen) }, enabled = !busy && chosen.size > 1) {
                Text("Merge ${chosen.size} selected")
            }
        }
        items(shown, ArtistSummary::id) { artist ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                CheckRow(
                    "${artist.name} (${plural(artist.releaseCount, "release")})",
                    artist.id in selected,
                    { model.toggle(artist.id) },
                    Modifier.weight(1f),
                )
                TextButton(
                    { enrich(artist.id) },
                    Modifier.semantics { contentDescription = "Enrich ${artist.name}" },
                ) { Text("Enrich") }
            }
        }
    }
}

@Composable
private fun Problem(load: Load<*>, onRetry: () -> Unit) {
    if (load !is Load.Failed) return
    Text(load.message, color = MaterialTheme.colorScheme.error)
    TextButton(onRetry) { Text("Try again") }
}

@Composable
private fun Suggestion(group: DuplicateArtistGroup, enabled: Boolean, onReview: () -> Unit) {
    Section(null) {
        for (artist in group.artists) {
            Text("${artist.name} (${plural(artist.releaseCount, "release")})")
        }
        TextButton(onReview, enabled = enabled) { Text("Review & merge") }
    }
}

@Composable
private fun ReviewDialog(
    model: MergeViewModel,
    review: MergeReview,
    onMerged: (targetId: String, sourceIds: List<String>) -> Unit,
) {
    val busy by model.busy.collectAsStateWithLifecycle()
    FormDialog(
        "Merge artists",
        if (busy) "Merging…" else "Merge",
        onDismiss = { if (!busy) model.dismiss() },
        onSubmit = { model.merge(onMerged) },
        enabled = review.canMerge && !busy,
    ) {
        Muted("Choose the artist that stays, and untick those that are somebody else.")
        for (artist in review.artists) ReviewRow(model, review, artist)
        if (review.canMerge) {
            Text("${review.target.name} will have ${plural(review.releaseCount, "release")}.")
            val aliases = review.newAliases
            Text(if (aliases.isEmpty()) "There are no new aliases." else "New aliases: ${aliases.joinToString()}")
        } else {
            Text("Choose at least two artists, and which one of them stays.")
        }
        Muted(
            "This cannot be undone, and happens on all of your devices. Audio files on disk are not modified.",
        )
        review.problem?.let { Text(it, color = MaterialTheme.colorScheme.error) }
    }
}

@Composable
private fun ReviewRow(model: MergeViewModel, review: MergeReview, artist: ArtistSummary) {
    val isIncluded = artist.id in review.included
    val isTarget = artist.id == review.targetId
    Row(verticalAlignment = Alignment.CenterVertically) {
        Checkbox(
            isIncluded,
            { model.include(artist.id, it) },
            Modifier.semantics { contentDescription = "Include ${artist.name}" },
        )
        Row(
            Modifier.fillMaxWidth()
                .selectable(isTarget, isIncluded, Role.RadioButton) { model.keep(artist.id) },
            Arrangement.spacedBy(8.dp),
            Alignment.CenterVertically,
        ) {
            RadioButton(isTarget, null, Modifier.padding(8.dp), enabled = isIncluded)
            Column {
                Text(artist.name)
                val about = listOfNotNull(artist.disambiguation, plural(artist.releaseCount, "release"))
                Muted(about.joinToString(" · "))
            }
        }
    }
}
