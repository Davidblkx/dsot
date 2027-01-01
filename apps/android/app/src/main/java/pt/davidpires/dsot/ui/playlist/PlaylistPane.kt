package pt.davidpires.dsot.ui.playlist

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import pt.davidpires.dsot.ffi.PlaylistDetails
import pt.davidpires.dsot.ffi.StartQueueRequest
import pt.davidpires.dsot.ui.common.ConfirmButton
import pt.davidpires.dsot.ui.common.Field
import pt.davidpires.dsot.ui.common.FormDialog
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Wrapping
import pt.davidpires.dsot.ui.common.duration
import pt.davidpires.dsot.ui.common.plural
import pt.davidpires.dsot.ui.library.LibraryKind
import pt.davidpires.dsot.ui.library.Shown
import pt.davidpires.dsot.ui.player.LocalPlayer
import pt.davidpires.dsot.ui.queue.ItemActions
import pt.davidpires.dsot.ui.queue.ItemRow

@Composable
fun PlaylistPane(model: PlaylistViewModel, id: String, open: (String) -> Unit, close: () -> Unit) {
    val loaded by model.playlist.collectAsStateWithLifecycle()
    val player = LocalPlayer.current
    LaunchedEffect(id) { model.show(id) }
    Shown(loaded, { it.playlist.id == id }, model::retry) { details ->
        val items = details.items
        val actions = ItemActions(
            play = { item, index ->
                player?.start(StartQueueRequest(playlistId = id, startIndex = index.toUInt()), item.title)
            },
            move = { item, index -> model.move(id, item.id, index) },
            remove = { item -> model.remove(id, item.id) },
        )
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 88.dp)) {
            item { Head(model, details, open, close) }
            itemsIndexed(items, { _, item -> item.id }) { index, item ->
                ItemRow(item, index, items.size, actions, Modifier.animateItem())
            }
            item {
                Muted(
                    if (items.isEmpty()) "Nothing is in this playlist yet. Add tracks and albums with " +
                        "the \u201c…\u201d button next to them."
                    else "Playing it starts a queue with these tracks. Changes made here later do not " +
                        "change that queue, unless you sync it under Queues.",
                    Modifier.padding(16.dp),
                )
            }
        }
    }
}

@Composable
private fun Head(
    model: PlaylistViewModel,
    details: PlaylistDetails,
    open: (String) -> Unit,
    close: () -> Unit,
) {
    val player = LocalPlayer.current
    val busy by model.busy.collectAsStateWithLifecycle()
    var editing by rememberSaveable { mutableStateOf(false) }
    val playlist = details.playlist
    Column(Modifier.padding(16.dp), Arrangement.spacedBy(8.dp)) {
        Text(playlist.name, style = MaterialTheme.typography.headlineMedium)
        playlist.description?.let { Text(it) }
        val length = details.items.sumOf { it.durationMs ?: 0u }
        Muted("${plural(details.items.size, "track")} · ${duration(length)}")
        Wrapping {
            if (player != null) {
                Button(
                    { player.start(StartQueueRequest(playlistId = playlist.id), playlist.name) },
                    enabled = details.items.isNotEmpty(),
                ) { Text("Play playlist") }
            }
            TextButton({ editing = true }, enabled = !busy) { Text("Edit") }
            val show = { id: String -> open(LibraryKind.Playlist.key(id)) }
            TextButton({ model.duplicate(playlist.id, show) }, enabled = !busy) { Text("Duplicate") }
            ConfirmButton(
                label = "Delete",
                title = "Delete ${playlist.name}?",
                text = "The playlist disappears from all of your devices. The music stays, and so " +
                    "do queues that were started with it.",
                onConfirm = { model.delete(playlist.id, close) },
                enabled = !busy,
            )
        }
    }
    if (editing) {
        val form = PlaylistForm(playlist.name, playlist.description.orEmpty())
        PlaylistDialog("Edit playlist", form, { editing = false }) { model.update(playlist.id, it) }
    }
}

@Composable
fun PlaylistDialog(
    title: String,
    initial: PlaylistForm,
    onDismiss: () -> Unit,
    onSubmit: (PlaylistForm) -> Unit,
) {
    var name by rememberSaveable { mutableStateOf(initial.name) }
    var description by rememberSaveable { mutableStateOf(initial.description) }
    val submit = {
        onDismiss()
        onSubmit(PlaylistForm(name, description))
    }
    FormDialog(title, "Save", onDismiss, submit, enabled = name.isNotBlank()) {
        Field("Name", name, { name = it })
        Field("Description", description, { description = it })
    }
}
