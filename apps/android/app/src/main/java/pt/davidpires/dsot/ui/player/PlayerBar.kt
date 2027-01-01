package pt.davidpires.dsot.ui.player

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.duration
import pt.davidpires.dsot.ui.common.valueOrNull
import pt.davidpires.dsot.ui.queue.LoopButton
import pt.davidpires.dsot.ui.queue.QueueViewModel
import pt.davidpires.dsot.ui.theme.DsotIcons

/** The track that plays, at the bottom of every screen. */
@Composable
fun PlayerBar(
    state: PlayerUiState,
    player: PlayerController,
    queues: QueueViewModel,
    openQueues: () -> Unit,
) {
    val sides = WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom
    val queue by queues.active.collectAsStateWithLifecycle()
    Surface(color = MaterialTheme.colorScheme.surfaceContainer) {
        Column(
            Modifier.fillMaxWidth()
                .windowInsetsPadding(WindowInsets.safeDrawing.only(sides))
                .padding(start = 16.dp, end = 8.dp, top = 4.dp, bottom = 4.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Title(state, Modifier.weight(1f).clickable(onClickLabel = "Open the queue", onClick = openQueues))
                queue.valueOrNull?.let { LoopButton(it.queue, queues) }
                IconButton(openQueues) { Icon(DsotIcons.Queue, "Queue") }
                IconButton(player::stop) { Icon(DsotIcons.Stop, "Stop") }
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Controls(state, player)
                Progress(state, player, Modifier.weight(1f).padding(horizontal = 8.dp))
            }
        }
    }
}

@Composable
private fun Progress(state: PlayerUiState, player: PlayerController, modifier: Modifier) {
    when (state.status) {
        PlayerStatus.Fetching -> Column(modifier) {
            Muted("Fetching the file…")
            LinearProgressIndicator(Modifier.fillMaxWidth().padding(vertical = 8.dp))
        }
        PlayerStatus.Error -> Text(
            state.error ?: "This file cannot be played.",
            modifier,
            color = MaterialTheme.colorScheme.error,
            style = MaterialTheme.typography.bodySmall,
        )
        else -> Position(state, player::seekTo, modifier)
    }
}

@Composable
private fun Title(state: PlayerUiState, modifier: Modifier) {
    val track = state.track
    Column(modifier) {
        Text(
            track?.title.orEmpty(),
            style = MaterialTheme.typography.bodyLarge,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        val about = listOfNotNull(track?.artist, track?.album)
        if (about.isNotEmpty()) {
            Text(
                about.joinToString(" · "),
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                style = MaterialTheme.typography.bodySmall,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun Controls(state: PlayerUiState, player: PlayerController) {
    val isInQueue = state.position != null
    IconButton(player::previous, enabled = isInQueue) { Icon(DsotIcons.Previous, "Previous") }
    IconButton(player::togglePlayPause, enabled = state.status != PlayerStatus.Fetching) {
        if (state.status == PlayerStatus.Playing) Icon(DsotIcons.Pause, "Pause")
        else Icon(DsotIcons.Play, "Play")
    }
    IconButton(player::next, enabled = isInQueue) { Icon(DsotIcons.Next, "Next") }
}

@Composable
private fun Position(state: PlayerUiState, seekTo: (Long) -> Unit, modifier: Modifier) {
    /** Where the slider is while it is dragged. */
    var dragged by remember { mutableStateOf<Float?>(null) }
    val length = state.durationMs ?: 0
    val position = dragged?.toLong() ?: state.positionMs.coerceIn(0, length)
    val elapsed = duration((position / 1000 * 1000).toULong())
    val total = duration(state.durationMs?.toULong())
    Row(modifier, Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
        Muted(elapsed)
        Slider(
            value = position.toFloat(),
            onValueChange = { dragged = it },
            modifier = Modifier.weight(1f).semantics {
                contentDescription = "Position"
                stateDescription = "$elapsed of $total"
            },
            enabled = length > 0 && state.status != PlayerStatus.Stopped,
            valueRange = 0f..maxOf(1f, length.toFloat()),
            onValueChangeFinished = {
                dragged?.let { seekTo(it.toLong()) }
                dragged = null
            },
        )
        Muted(total)
    }
}
