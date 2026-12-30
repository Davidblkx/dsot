package pt.davidpires.dsot.ui.library

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import pt.davidpires.dsot.Services
import pt.davidpires.dsot.ffi.Artist
import pt.davidpires.dsot.ffi.SearchResults
import pt.davidpires.dsot.ui.common.EntryRow
import pt.davidpires.dsot.ui.common.Heading
import pt.davidpires.dsot.ui.common.ListDetail
import pt.davidpires.dsot.ui.common.Loaded
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Screen
import pt.davidpires.dsot.ui.common.valueOrNull
import pt.davidpires.dsot.ui.theme.DsotIcons

@Composable
fun LibraryScreen(services: Services) {
    val model = viewModel { LibraryViewModel(services.repository) }
    var creating by rememberSaveable { mutableStateOf(false) }
    Screen(
        title = "Library",
        messages = model.messages,
        button = {
            ExtendedFloatingActionButton(
                text = { Text("Add artist") },
                icon = { Icon(DsotIcons.Add, null) },
                onClick = { creating = true },
            )
        },
    ) {
        ListDetail(
            nothing = "Choose an artist.",
            list = { selected, open ->
                LaunchedEffect(model) { model.opened.collect(open) }
                LibraryList(model, selected, open)
            },
            detail = { id, close ->
                LaunchedEffect(id) { model.show(id) }
                ArtistPane(model, id, close)
            },
        )
    }
    if (creating) {
        ArtistDialog("Add artist", ArtistForm(), { creating = false }, model::create)
    }
}

@Composable
private fun LibraryList(model: LibraryViewModel, selected: String?, open: (String) -> Unit) {
    val query by model.query.collectAsStateWithLifecycle()
    val artists by model.artists.collectAsStateWithLifecycle()
    val results by model.results.collectAsStateWithLifecycle()
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 88.dp)) {
        item { SearchField(query, model::setQuery) }
        val found = results.valueOrNull
        when {
            query.isBlank() -> item { Loaded(artists, model::retry) { EmptyLibrary(it) } }
            found == null -> item { Loaded(results, model::retry) {} }
            else -> hits(found, selected, open, model)
        }
        if (query.isBlank()) {
            items(artists.valueOrNull.orEmpty(), Artist::id) { ArtistRow(it, selected, open) }
        }
    }
}

@Composable
private fun EmptyLibrary(artists: List<Artist>) {
    if (artists.isNotEmpty()) return
    Muted(
        "Your library is empty. Import a folder of music under Storage, find releases in the " +
            "Catalog, or pair another device under Devices.",
        Modifier.padding(16.dp),
    )
}

@Composable
private fun SearchField(query: String, onChange: (String) -> Unit) {
    OutlinedTextField(
        query,
        onChange,
        Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
        placeholder = { Text("Search the library") },
        leadingIcon = { Icon(DsotIcons.Search, null) },
        trailingIcon = {
            if (query.isNotEmpty()) {
                IconButton({ onChange("") }) { Icon(DsotIcons.Close, "Clear") }
            }
        },
        singleLine = true,
    )
}

@Composable
private fun ArtistRow(artist: Artist, selected: String?, open: (String) -> Unit) {
    EntryRow(artist.name, artist.disambiguation, artist.id == selected) { open(artist.id) }
}

private fun LazyListScope.hits(
    found: SearchResults,
    selected: String?,
    open: (String) -> Unit,
    model: LibraryViewModel,
) {
    group("Artists", found.artists) { ArtistRow(it, selected, open) }
    group("Release groups", found.releaseGroups) { group ->
        EntryRow(group.title, group.primaryType) { model.openReleaseGroup(group.id, group.artistId) }
    }
    group("Releases", found.releases) { release ->
        EntryRow(release.title, release.releaseDate) { model.openRelease(release.id) }
    }
    group("Recordings", found.recordings) { recording ->
        EntryRow(recording.title, null) { model.openRecording(recording.id) }
    }
    val sizes = with(found) { listOf(artists, releaseGroups, releases, recordings) }
    if (sizes.all { it.isEmpty() }) item { Muted("Nothing found.", Modifier.padding(16.dp)) }
}

private fun <T> LazyListScope.group(title: String, hits: List<T>, row: @Composable (T) -> Unit) {
    if (hits.isEmpty()) return
    item { Heading(title, Modifier.padding(start = 16.dp, top = 16.dp)) }
    items(hits) { row(it) }
}
