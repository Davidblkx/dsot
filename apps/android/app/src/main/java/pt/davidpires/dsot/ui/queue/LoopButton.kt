package pt.davidpires.dsot.ui.queue

import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import pt.davidpires.dsot.ffi.LoopMode
import pt.davidpires.dsot.ffi.Queue
import pt.davidpires.dsot.ui.theme.DsotIcons

val LoopMode.label: String
    get() = when (this) {
        LoopMode.OFF -> "Loop: off"
        LoopMode.QUEUE -> "Loop: the queue"
        LoopMode.TRACK -> "Loop: this track"
    }

/** Goes through the ways to repeat a queue. */
@Composable
fun LoopButton(queue: Queue, model: QueueViewModel) {
    val busy by model.busy.collectAsStateWithLifecycle()
    val mode = queue.loopMode
    IconButton({ model.nextLoop(queue.id, mode) }, enabled = !busy) {
        BadgedBox({ if (mode == LoopMode.TRACK) Badge { Text("1") } }) {
            val color =
                if (mode == LoopMode.OFF) LocalContentColor.current else MaterialTheme.colorScheme.primary
            Icon(DsotIcons.Loop, mode.label, tint = color)
        }
    }
}
