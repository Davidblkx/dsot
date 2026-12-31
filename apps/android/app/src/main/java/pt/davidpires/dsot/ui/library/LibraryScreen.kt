package pt.davidpires.dsot.ui.library

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import pt.davidpires.dsot.Services
import pt.davidpires.dsot.data.AppearanceStore
import pt.davidpires.dsot.ffi.ArtistSummary
import pt.davidpires.dsot.ffi.SearchResults
import pt.davidpires.dsot.ui.common.EntryRow
import pt.davidpires.dsot.ui.common.Heading
import pt.davidpires.dsot.ui.common.ListDetail
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.Loaded
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Screen
import pt.davidpires.dsot.ui.common.plural
import pt.davidpires.dsot.ui.player.LocalPlayer
import pt.davidpires.dsot.ui.player.TrackInfo
import pt.davidpires.dsot.ui.theme.DsotIcons

@Composable
fun LibraryScreen(services: Services) {
    val model = viewModel { LibraryViewModel(services.repository) }
    var merging by rememberSaveable { mutableStateOf(false) }
    var enriching by rememberSaveable { mutableStateOf<String?>(null) }
    val states = rememberSaveableStateHolder()
    val enrich = { id: String -> enriching = id }
    // Keeps the chosen artist while the other one is shown.
    states.SaveableStateProvider(if (merging) "merge" else "library") {
        if (merging) {
            MergeScreen(services, enrich, model::merged) { merging = false }
        } else {
            Artists(services, model, enrich) { merging = true }
        }
    }
    enriching?.let { id -> EnrichDialog(services, id) { enriching = null } }
}

@Composable
private fun Artists(
    services: Services,
    model: LibraryViewModel,
    enrich: (String) -> Unit,
    merge: () -> Unit,
) {
    var creating by rememberSaveable { mutableStateOf(false) }
    Screen(
        title = "Library",
        messages = model.messages,
        actions = { IconButton(merge) { Icon(DsotIcons.Merge, "Merge & enrich") } },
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
                LibraryList(model, services.appearance, selected, open)
            },
            detail = { id, close ->
                LaunchedEffect(id) { model.show(id) }
                ArtistPane(model, id, { enrich(id) }, close)
            },
        )
    }
    if (creating) {
        ArtistDialog("Add artist", ArtistForm(), { creating = false }, model::create)
    }
}

@Composable
private fun LibraryList(
    model: LibraryViewModel,
    store: AppearanceStore,
    selected: String?,
    open: (String) -> Unit,
) {
    val query by model.query.collectAsStateWithLifecycle()
    val artists by model.artists.collectAsStateWithLifecycle()
    val appearance by store.appearance.collectAsStateWithLifecycle()
    val isGrid = appearance.libraryGrid
    Row(
        Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
        Arrangement.spacedBy(8.dp),
        Alignment.CenterVertically,
    ) {
        SearchField(query, model::setQuery, Modifier.weight(1f))
        IconButton({ store.set(appearance.copy(libraryGrid = !isGrid)) }) {
            if (isGrid) Icon(DsotIcons.Rows, "Show as list") else Icon(DsotIcons.Grid, "Show as grid")
        }
    }
    if (query.isNotBlank()) {
        Hits(model, selected, open)
    } else {
        Loaded(artists, model::retry) { all ->
            when {
                all.isEmpty() -> EmptyLibrary()
                isGrid -> ArtistGrid(all, selected, open)
                else -> LazyColumn(Modifier.fillMaxSize(), contentPadding = BELOW_BUTTON) {
                    items(all, ArtistSummary::id) { artist ->
                        EntryRow(artist.name, artist.disambiguation, artist.id == selected) {
                            open(artist.id)
                        }
                    }
                }
            }
        }
    }
}

/** The last entry can be scrolled above the button. */
private val BELOW_BUTTON = PaddingValues(bottom = 88.dp)

@Composable
private fun ArtistGrid(artists: List<ArtistSummary>, selected: String?, open: (String) -> Unit) {
    LazyVerticalGrid(
        GridCells.Adaptive(160.dp),
        Modifier.fillMaxSize().padding(horizontal = 16.dp),
        contentPadding = BELOW_BUTTON,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        items(artists, ArtistSummary::id) { ArtistCard(it, it.id == selected) { open(it.id) } }
    }
}

@Composable
private fun ArtistCard(artist: ArtistSummary, isSelected: Boolean, onClick: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val color = if (isSelected) scheme.secondaryContainer else scheme.surfaceContainer
    OutlinedCard(
        onClick,
        Modifier.fillMaxWidth(),
        colors = CardDefaults.outlinedCardColors(color),
        border = BorderStroke(1.dp, scheme.outlineVariant),
    ) {
        Column(Modifier.padding(16.dp), Arrangement.spacedBy(4.dp)) {
            Text(
                artist.name,
                style = MaterialTheme.typography.titleMedium,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            Muted(plural(artist.releaseCount, "release"))
        }
    }
}

@Composable
private fun EmptyLibrary() {
    Muted(
        "Your library is empty. Import a folder of music under Storage, find releases in the " +
            "Catalog, or pair another device under Devices.",
        Modifier.padding(16.dp),
    )
}

@Composable
private fun SearchField(query: String, onChange: (String) -> Unit, modifier: Modifier) {
    OutlinedTextField(
        query,
        onChange,
        modifier,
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
private fun Hits(model: LibraryViewModel, selected: String?, open: (String) -> Unit) {
    val results by model.results.collectAsStateWithLifecycle()
    // There are none until the search started.
    val current = results.takeUnless { it is Load.Ready && it.value == null } ?: Load.Loading
    Loaded(current, model::retry) { found ->
        LazyColumn(Modifier.fillMaxSize(), contentPadding = BELOW_BUTTON) {
            if (found != null) hits(found, selected, open, model)
        }
    }
}

private fun LazyListScope.hits(
    found: SearchResults,
    selected: String?,
    open: (String) -> Unit,
    model: LibraryViewModel,
) {
    group("Artists", found.artists) { artist ->
        EntryRow(artist.name, artist.disambiguation, artist.id == selected) { open(artist.id) }
    }
    group("Release groups", found.releaseGroups) { group ->
        EntryRow(group.title, group.primaryType) { model.openReleaseGroup(group.id, group.artistId) }
    }
    group("Releases", found.releases) { release ->
        EntryRow(release.title, release.releaseDate) { model.openRelease(release.id) }
    }
    group("Recordings", found.recordings) { recording ->
        val player = LocalPlayer.current
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.weight(1f)) {
                EntryRow(recording.title, null) { model.openRecording(recording.id) }
            }
            if (player != null && recording.id in found.playableRecordings) {
                IconButton({ player.playRecording(recording.id, TrackInfo(recording.title)) }) {
                    Icon(DsotIcons.Play, "Play ${recording.title}")
                }
            }
        }
    }
    val sizes = with(found) { listOf(artists, releaseGroups, releases, recordings) }
    if (sizes.all { it.isEmpty() }) item { Muted("Nothing found.", Modifier.padding(16.dp)) }
}

private fun <T> LazyListScope.group(title: String, hits: List<T>, row: @Composable (T) -> Unit) {
    if (hits.isEmpty()) return
    item { Heading(title, Modifier.padding(start = 16.dp, top = 16.dp)) }
    items(hits) { row(it) }
}
