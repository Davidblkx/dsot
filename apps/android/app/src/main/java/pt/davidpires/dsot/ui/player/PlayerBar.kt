package pt.davidpires.dsot.ui.player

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
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.duration
import pt.davidpires.dsot.ui.theme.DsotIcons

/** The track that plays, at the bottom of every screen. */
@Composable
fun PlayerBar(state: PlayerUiState, player: PlayerController) {
    val sides = WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom
    Surface(color = MaterialTheme.colorScheme.surfaceContainer) {
        Column(
            Modifier.fillMaxWidth()
                .windowInsetsPadding(WindowInsets.safeDrawing.only(sides))
                .padding(start = 16.dp, end = 8.dp, top = 4.dp, bottom = 4.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Title(state, Modifier.weight(1f))
                Controls(state, player)
            }
            when (state.status) {
                PlayerStatus.Fetching -> {
                    Muted("Fetching the file…")
                    LinearProgressIndicator(Modifier.fillMaxWidth().padding(vertical = 8.dp))
                }
                PlayerStatus.Error -> Text(
                    state.error ?: "This file cannot be played.",
                    color = MaterialTheme.colorScheme.error,
                    style = MaterialTheme.typography.bodySmall,
                )
                else -> Position(state, player::seekTo)
            }
        }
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
    IconButton(player::togglePlayPause, enabled = state.status != PlayerStatus.Fetching) {
        if (state.status == PlayerStatus.Playing) Icon(DsotIcons.Pause, "Pause")
        else Icon(DsotIcons.Play, "Play")
    }
    IconButton(player::stop) { Icon(DsotIcons.Stop, "Stop") }
}

@Composable
private fun Position(state: PlayerUiState, seekTo: (Long) -> Unit) {
    /** Where the slider is while it is dragged. */
    var dragged by remember { mutableStateOf<Float?>(null) }
    val length = state.durationMs ?: 0
    val position = dragged?.toLong() ?: state.positionMs.coerceIn(0, length)
    val elapsed = duration((position / 1000 * 1000).toULong())
    val total = duration(state.durationMs?.toULong())
    Row(Modifier, Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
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
