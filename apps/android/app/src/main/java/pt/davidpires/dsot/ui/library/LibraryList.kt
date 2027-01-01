package pt.davidpires.dsot.ui.library

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.PrimaryScrollableTabRow
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import pt.davidpires.dsot.data.AppearanceStore
import pt.davidpires.dsot.data.LibraryTab
import pt.davidpires.dsot.ui.common.EntryRow
import pt.davidpires.dsot.ui.common.Loaded
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Wrapping
import pt.davidpires.dsot.ui.common.duration
import pt.davidpires.dsot.ui.common.plural
import pt.davidpires.dsot.ui.playlist.PlaylistViewModel
import pt.davidpires.dsot.ui.theme.DsotIcons

/** A row or a card. */
private data class Entry(
    /** See [LibraryKind]. */
    val key: String,
    val title: String,
    val about: String?,
    /** On a card, which has more room. */
    val details: String? = about,
)

@Composable
fun LibraryList(
    model: LibraryViewModel,
    playlists: PlaylistViewModel,
    store: AppearanceStore,
    selected: String?,
    open: (String) -> Unit,
) {
    val query by model.query.collectAsStateWithLifecycle()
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
    if (query.isNotBlank()) return Hits(model, selected, open)
    Tabs(appearance.libraryTab) { store.set(appearance.copy(libraryTab = it)) }
    when (appearance.libraryTab) {
        LibraryTab.Artists -> Artists(model, isGrid, selected, open)
        LibraryTab.Albums -> Albums(model, isGrid, selected, open)
        LibraryTab.Composers -> Composers(model, isGrid, selected, open)
        LibraryTab.Playlists -> Playlists(playlists, isGrid, selected, open)
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Tabs(selected: LibraryTab, onSelect: (LibraryTab) -> Unit) {
    // Four do not fit on a narrow phone.
    PrimaryScrollableTabRow(selected.ordinal, edgePadding = 0.dp) {
        for (tab in LibraryTab.entries) {
            Tab(tab == selected, { onSelect(tab) }, text = { Text(tab.name, maxLines = 1) })
        }
    }
}

@Composable
private fun Artists(
    model: LibraryViewModel,
    isGrid: Boolean,
    selected: String?,
    open: (String) -> Unit,
) {
    val artists by model.artists.collectAsStateWithLifecycle()
    Loaded(artists, model::retry) { all ->
        val entries = all.map {
            val count = plural(it.releaseCount, "release")
            Entry(LibraryKind.Artist.key(it.id), it.name, it.disambiguation, count)
        }
        Entries(entries, EMPTY_LIBRARY, isGrid, selected, open)
    }
}

@Composable
private fun Albums(
    model: LibraryViewModel,
    isGrid: Boolean,
    selected: String?,
    open: (String) -> Unit,
) {
    val albums by model.albums.collectAsStateWithLifecycle()
    val order by model.order.collectAsStateWithLifecycle()
    Loaded(albums, model::retry) { all ->
        Column {
            if (all.isNotEmpty()) {
                Wrapping(Modifier.padding(horizontal = 16.dp)) {
                    for (choice in AlbumOrder.entries) {
                        FilterChip(
                            choice == order,
                            { model.setOrder(choice) },
                            { Text(choice.label) },
                        )
                    }
                }
            }
            val entries = remember(all, order) {
                order.sort(all).map { Entry(it.key, it.title, it.about()) }
            }
            Entries(entries, EMPTY_LIBRARY, isGrid, selected, open)
        }
    }
}

@Composable
private fun Composers(
    model: LibraryViewModel,
    isGrid: Boolean,
    selected: String?,
    open: (String) -> Unit,
) {
    val composers by model.composers.collectAsStateWithLifecycle()
    Loaded(composers, model::retry) { all ->
        val entries = all.map { (composer, count) ->
            val about = listOfNotNull(composer.disambiguation, plural(count, "album"))
            Entry(LibraryKind.Composer.key(composer.id), composer.name, about.joinToString(" · "))
        }
        val nothing = "No composers yet. Add those of your classical music here, and choose them " +
            "for an album with \u201cEdit album\u201d."
        Entries(entries, nothing, isGrid, selected, open)
    }
}

@Composable
private fun Playlists(
    model: PlaylistViewModel,
    isGrid: Boolean,
    selected: String?,
    open: (String) -> Unit,
) {
    val playlists by model.playlists.collectAsStateWithLifecycle()
    Loaded(playlists, model::retry) { all ->
        val entries = all.map {
            val about = "${plural(it.trackCount, "track")} · ${duration(it.totalDurationMs)}"
            Entry(LibraryKind.Playlist.key(it.playlist.id), it.playlist.name, about)
        }
        val nothing = "No playlists yet. Create one here, or with the \u201c…\u201d button next to " +
            "a track or an album."
        Entries(entries, nothing, isGrid, selected, open)
    }
}

private const val EMPTY_LIBRARY =
    "Your library is empty. Import a folder of music under Storage, find releases in the " +
        "Catalog, or pair another device under Devices."

/** The last entry can be scrolled above the button. */
internal val BELOW_BUTTON = PaddingValues(bottom = 88.dp)

@Composable
private fun Entries(
    entries: List<Entry>,
    nothing: String,
    isGrid: Boolean,
    selected: String?,
    open: (String) -> Unit,
) {
    when {
        entries.isEmpty() -> Muted(nothing, Modifier.padding(16.dp))
        isGrid -> LazyVerticalGrid(
            GridCells.Adaptive(160.dp),
            Modifier.fillMaxSize().padding(horizontal = 16.dp),
            contentPadding = BELOW_BUTTON,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            items(entries, Entry::key) { EntryCard(it, it.key == selected) { open(it.key) } }
        }
        else -> LazyColumn(Modifier.fillMaxSize(), contentPadding = BELOW_BUTTON) {
            items(entries, Entry::key) { entry ->
                EntryRow(entry.title, entry.about, entry.key == selected) { open(entry.key) }
            }
        }
    }
}

@Composable
private fun EntryCard(entry: Entry, isSelected: Boolean, onClick: () -> Unit) {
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
                entry.title,
                style = MaterialTheme.typography.titleMedium,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            entry.details?.let { Muted(it) }
        }
    }
}
