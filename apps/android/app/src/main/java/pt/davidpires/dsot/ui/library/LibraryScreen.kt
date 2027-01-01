package pt.davidpires.dsot.ui.library

import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import kotlinx.coroutines.flow.merge
import pt.davidpires.dsot.Services
import pt.davidpires.dsot.data.LibraryTab
import pt.davidpires.dsot.ui.common.ListDetail
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.Loaded
import pt.davidpires.dsot.ui.common.LocalOpenQueues
import pt.davidpires.dsot.ui.common.Screen
import pt.davidpires.dsot.ui.playlist.PlaylistDialog
import pt.davidpires.dsot.ui.playlist.PlaylistForm
import pt.davidpires.dsot.ui.playlist.PlaylistPane
import pt.davidpires.dsot.ui.playlist.PlaylistViewModel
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
            Library(services, model, enrich) { merging = true }
        }
    }
    enriching?.let { id -> EnrichDialog(services, id) { enriching = null } }
}

@Composable
private fun Library(
    services: Services,
    model: LibraryViewModel,
    enrich: (String) -> Unit,
    merge: () -> Unit,
) {
    val albums = viewModel { AlbumViewModel(services.repository) }
    val composers = viewModel { ComposerViewModel(services.repository) }
    val playlists = viewModel { PlaylistViewModel(services.repository) }
    val messages = remember(model, albums, composers, playlists) {
        merge(model.messages, albums.messages, composers.messages, playlists.messages)
    }
    val appearance by services.appearance.appearance.collectAsStateWithLifecycle()
    val tab = appearance.libraryTab
    Screen(
        title = "Library",
        messages = messages,
        actions = {
            LocalOpenQueues.current?.let { open ->
                IconButton(open) { Icon(DsotIcons.Queue, "Queues") }
            }
            IconButton(merge) { Icon(DsotIcons.Merge, "Merge & enrich") }
        },
        button = { AddButton(model, playlists, tab) },
    ) {
        ListDetail(
            nothing = when (tab) {
                LibraryTab.Artists -> "Choose an artist."
                LibraryTab.Albums -> "Choose an album."
                LibraryTab.Composers -> "Choose a composer."
                LibraryTab.Playlists -> "Choose a playlist."
            },
            hasHistory = true,
            list = { selected, open ->
                LaunchedEffect(model) { model.opened.collect(open) }
                LibraryList(model, playlists, services.appearance, selected, open)
            },
            detail = { key, open, close ->
                val (kind, id) = parseKey(key) ?: return@ListDetail
                when (kind) {
                    LibraryKind.Artist -> {
                        LaunchedEffect(id) { model.show(id) }
                        ArtistPane(model, id, { enrich(id) }, open, close)
                    }
                    LibraryKind.Album -> AlbumPane(albums, id, open)
                    LibraryKind.Release -> ReleasePane(services, albums, id, open, close)
                    LibraryKind.Composer -> ComposerPane(composers, id, open, close)
                    LibraryKind.Playlist -> PlaylistPane(playlists, id, open, close)
                }
            },
        )
    }
}

/** Albums come with their releases, from the catalog or from files. */
@Composable
private fun AddButton(model: LibraryViewModel, playlists: PlaylistViewModel, tab: LibraryTab) {
    var creating by rememberSaveable { mutableStateOf(false) }
    if (tab == LibraryTab.Albums) return
    val label = when (tab) {
        LibraryTab.Artists -> "Add artist"
        LibraryTab.Playlists -> "New playlist"
        else -> "Add composer"
    }
    ExtendedFloatingActionButton(
        text = { Text(label) },
        // The text is hidden from screen readers.
        icon = { Icon(DsotIcons.Add, label) },
        onClick = { creating = true },
    )
    val close = { creating = false }
    if (creating && tab == LibraryTab.Playlists) {
        PlaylistDialog(label, PlaylistForm(), close) { form ->
            playlists.create(form) { model.open(LibraryKind.Playlist.key(it)) }
        }
    } else if (creating) {
        PersonDialog(label, PersonForm(), close) {
            if (tab == LibraryTab.Artists) model.create(it) else model.createComposer(it)
        }
    }
}

/** What was loaded, unless that is still what was chosen before. */
@Composable
internal fun <T : Any> Shown(
    load: Load<T?>,
    isChosen: (T) -> Boolean,
    onRetry: () -> Unit,
    content: @Composable (T) -> Unit,
) {
    val current = load.takeUnless { it is Load.Ready && it.value?.let(isChosen) != true }
    Loaded(current ?: Load.Loading, onRetry) { value -> if (value != null) content(value) }
}
