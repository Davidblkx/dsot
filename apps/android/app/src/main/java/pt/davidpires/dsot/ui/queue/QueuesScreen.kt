package pt.davidpires.dsot.ui.queue

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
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
import kotlinx.coroutines.flow.emptyFlow
import pt.davidpires.dsot.auto.title
import pt.davidpires.dsot.ffi.QueueDetails
import pt.davidpires.dsot.ffi.QueueSummary
import pt.davidpires.dsot.ui.common.Badge
import pt.davidpires.dsot.ui.common.ConfirmButton
import pt.davidpires.dsot.ui.common.Heading
import pt.davidpires.dsot.ui.common.Loaded
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Screen
import pt.davidpires.dsot.ui.common.Wrapping
import pt.davidpires.dsot.ui.common.duration
import pt.davidpires.dsot.ui.common.moment
import pt.davidpires.dsot.ui.common.plural
import pt.davidpires.dsot.ui.common.valueOrNull
import pt.davidpires.dsot.ui.player.PlayerController

/** The queue of this device, and those to go on with. */
@Composable
fun QueuesScreen(model: QueueViewModel, player: PlayerController) {
    val active by model.active.collectAsStateWithLifecycle()
    val saved by model.saved.collectAsStateWithLifecycle()
    Screen("Queues", emptyFlow()) {
        Loaded(active, model::retry) { queue ->
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 24.dp)) {
                if (queue == null) {
                    item {
                        Muted(
                            "Nothing is in the queue. Play an album, a playlist or a track to start one.",
                            Modifier.padding(16.dp),
                        )
                    }
                } else {
                    activeQueue(queue, model, player)
                }
                item { Heading("Saved queues", Modifier.padding(16.dp)) }
                val others = saved.valueOrNull.orEmpty()
                items(others, { it.queue.id }) { SavedQueue(it, model, player) }
                if (others.isEmpty()) {
                    item { Muted("There are no other queues.", Modifier.padding(horizontal = 16.dp)) }
                }
            }
        }
    }
}

private fun LazyListScope.activeQueue(
    details: QueueDetails,
    model: QueueViewModel,
    player: PlayerController,
) {
    val id = details.queue.id
    item { ActiveHead(details, model, player) }
    val actions = ItemActions(
        play = { item, _ -> player.playItem(id, item) },
        move = { item, index -> model.move(id, item.id, index) },
        remove = { item -> model.remove(id, item.id) },
    )
    itemsIndexed(details.items, { _, item -> item.id }) { index, item ->
        ItemRow(
            item,
            index,
            details.items.size,
            actions,
            Modifier.animateItem(),
            isCurrent = item.id == details.activeItemId,
        )
    }
}

@Composable
private fun ActiveHead(details: QueueDetails, model: QueueViewModel, player: PlayerController) {
    val queue = details.queue
    val state by player.state.collectAsStateWithLifecycle()
    val busy by model.busy.collectAsStateWithLifecycle()
    Column(Modifier.padding(16.dp), Arrangement.spacedBy(8.dp)) {
        Text(queue.title, style = MaterialTheme.typography.headlineSmall)
        val length = details.items.sumOf { it.durationMs ?: 0u }
        val count = plural(details.items.size, "track")
        Muted("Started on ${queue.deviceName} · $count · ${duration(length)}")
        Wrapping {
            if (state.position?.queueId != queue.id) {
                Button({ player.resume(queue.id, queue.title) }, enabled = details.items.isNotEmpty()) {
                    Text("Play")
                }
            }
            TextButton({ model.shuffle(queue.id) }, enabled = !busy) { Text("Shuffle") }
            TextButton({ model.nextLoop(queue.id, queue.loopMode) }, enabled = !busy) {
                Text(queue.loopMode.label)
            }
            PlaylistButtons(details, model, busy)
        }
    }
}

@Composable
private fun PlaylistButtons(details: QueueDetails, model: QueueViewModel, busy: Boolean) {
    var syncing by rememberSaveable { mutableStateOf(false) }
    var saving by rememberSaveable { mutableStateOf(false) }
    val queue = details.queue
    TextButton({ syncing = true }, enabled = !busy) { Text("Sync to playlist") }
    TextButton({ saving = true }, enabled = !busy) { Text("Save as playlist") }
    if (syncing) {
        PlaylistChooser(
            model,
            "Sync to playlist",
            { syncing = false },
            about = "The queue gets the tracks of the playlist instead of its own. What plays now goes on.",
        ) {
            syncing = false
            model.syncToPlaylist(queue.id, it.playlist.id)
        }
    }
    if (saving) {
        NameDialog("Save as playlist", queue.name.orEmpty(), { saving = false }) {
            model.saveAsPlaylist(queue.id, it)
        }
    }
}

@Composable
private fun SavedQueue(summary: QueueSummary, model: QueueViewModel, player: PlayerController) {
    val queue = summary.queue
    Column(Modifier.padding(horizontal = 16.dp, vertical = 8.dp), Arrangement.spacedBy(4.dp)) {
        Text(queue.title, style = MaterialTheme.typography.titleMedium)
        val about = listOfNotNull(
            queue.deviceName,
            moment(queue.updatedAtMs),
            plural(summary.trackCount, "track"),
            duration(summary.totalDurationMs),
            summary.activeTrackTitle?.let { "at \u201c$it\u201d" },
        )
        Muted(about.joinToString(" · "))
        if (queue.live) Badge("In use")
        Wrapping {
            TextButton({ player.resume(queue.id, queue.title) }) { Text("Resume") }
            ConfirmButton(
                label = "Delete",
                title = "Delete ${queue.title}?",
                text = "The queue disappears from all of your devices. A device that plays it " +
                    "stops at the end of the track.",
                onConfirm = { model.delete(queue.id) },
            )
        }
    }
}
