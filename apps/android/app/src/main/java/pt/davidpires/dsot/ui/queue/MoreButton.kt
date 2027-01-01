package pt.davidpires.dsot.ui.queue

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import pt.davidpires.dsot.ffi.PlaylistSummary
import pt.davidpires.dsot.ui.common.EntryRow
import pt.davidpires.dsot.ui.common.Field
import pt.davidpires.dsot.ui.common.FormDialog
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.plural
import pt.davidpires.dsot.ui.theme.DsotIcons

private enum class Step { Closed, Menu, Choose, Create }

/** What else can be done with recordings than playing them. */
@Composable
fun MoreButton(chosen: Chosen) {
    val queues = LocalQueues.current ?: return
    var step by rememberSaveable { mutableStateOf(Step.Closed) }
    val close = { step = Step.Closed }
    Box {
        IconButton({ step = Step.Menu }) { Icon(DsotIcons.More, "More for ${chosen.title}") }
        DropdownMenu(step == Step.Menu, close) {
            DropdownMenuItem({ Text("Play next") }, {
                close()
                queues.enqueue(chosen, next = true)
            })
            DropdownMenuItem({ Text("Add to queue") }, {
                close()
                queues.enqueue(chosen, next = false)
            })
            DropdownMenuItem({ Text("Add to playlist…") }, { step = Step.Choose })
        }
    }
    when (step) {
        Step.Choose -> PlaylistChooser(
            queues,
            "Add to playlist",
            close,
            onCreate = { step = Step.Create },
        ) {
            close()
            queues.addToPlaylist(chosen, it)
        }
        Step.Create -> NameDialog("New playlist", "", close) { queues.addToNewPlaylist(chosen, it) }
        else -> Unit
    }
}

@Composable
fun PlaylistChooser(
    queues: QueueViewModel,
    title: String,
    onDismiss: () -> Unit,
    about: String? = null,
    onCreate: (() -> Unit)? = null,
    onChoose: (PlaylistSummary) -> Unit,
) {
    val playlists by queues.playlists.collectAsStateWithLifecycle()
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = {
            Column(Modifier.heightIn(max = 400.dp).verticalScroll(rememberScrollState())) {
                about?.let { Muted(it) }
                when (val load = playlists) {
                    is Load.Ready -> {
                        if (load.value.isEmpty()) Muted("There are no playlists yet.")
                        for (choice in load.value) {
                            EntryRow(choice.playlist.name, plural(choice.trackCount, "track")) { onChoose(choice) }
                        }
                    }
                    is Load.Failed -> Muted(load.message)
                    Load.Loading -> Unit
                }
            }
        },
        confirmButton = { onCreate?.let { TextButton(it) { Text("New playlist") } } },
        dismissButton = { TextButton(onDismiss) { Text("Cancel") } },
    )
}

@Composable
fun NameDialog(title: String, initial: String, onDismiss: () -> Unit, onSubmit: (String) -> Unit) {
    var name by rememberSaveable { mutableStateOf(initial) }
    val submit = {
        onDismiss()
        onSubmit(name)
    }
    FormDialog(title, "Save", onDismiss, submit, enabled = name.isNotBlank()) {
        Field("Name", name, { name = it })
    }
}
