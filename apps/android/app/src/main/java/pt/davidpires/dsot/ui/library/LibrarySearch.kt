package pt.davidpires.dsot.ui.library

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import pt.davidpires.dsot.ffi.SearchResults
import pt.davidpires.dsot.ffi.StartQueueRequest
import pt.davidpires.dsot.ui.common.EntryRow
import pt.davidpires.dsot.ui.common.Heading
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.Loaded
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.player.LocalPlayer
import pt.davidpires.dsot.ui.queue.Chosen
import pt.davidpires.dsot.ui.queue.MoreButton
import pt.davidpires.dsot.ui.theme.DsotIcons

@Composable
fun SearchField(query: String, onChange: (String) -> Unit, modifier: Modifier) {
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
fun Hits(model: LibraryViewModel, selected: String?, open: (String) -> Unit) {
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
        EntryRow(artist.name, artist.disambiguation, LibraryKind.Artist.key(artist.id) == selected) {
            open(LibraryKind.Artist.key(artist.id))
        }
    }
    group("Composers", found.composers) { composer ->
        EntryRow(composer.name, composer.disambiguation) {
            open(LibraryKind.Composer.key(composer.id))
        }
    }
    group("Albums", found.releaseGroups) { group ->
        val about = listOfNotNull(typeName(group.primaryType), group.firstReleaseYear?.toString())
        EntryRow(group.title, about.joinToString(" · ")) { model.openAlbum(group.id) }
    }
    group("Album releases", found.releases) { release ->
        EntryRow(release.title, release.editionName) { open(LibraryKind.Release.key(release.id)) }
    }
    group("Playlists", found.playlists) { playlist ->
        EntryRow(playlist.name, playlist.description) {
            open(LibraryKind.Playlist.key(playlist.id))
        }
    }
    group("Recordings", found.recordings) { recording ->
        val player = LocalPlayer.current
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.weight(1f)) {
                EntryRow(recording.title, null) { model.openRecording(recording.id) }
            }
            if (player != null && recording.id in found.playableRecordings) {
                IconButton(
                    { player.start(StartQueueRequest(listOf(recording.id)), recording.title) },
                ) {
                    Icon(DsotIcons.Play, "Play ${recording.title}")
                }
            }
            MoreButton(Chosen(recording.title, listOf(recording.id)))
        }
    }
    val sizes = with(found) {
        listOf(artists, composers, releaseGroups, releases, playlists, recordings)
    }
    if (sizes.all { it.isEmpty() }) item { Muted("Nothing found.", Modifier.padding(16.dp)) }
}

private fun <T> LazyListScope.group(title: String, hits: List<T>, row: @Composable (T) -> Unit) {
    if (hits.isEmpty()) return
    item { Heading(title, Modifier.padding(start = 16.dp, top = 16.dp)) }
    items(hits) { row(it) }
}
