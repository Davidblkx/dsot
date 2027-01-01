package pt.davidpires.dsot.ui.queue

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import kotlin.math.roundToInt
import pt.davidpires.dsot.ffi.ListItem
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.duration
import pt.davidpires.dsot.ui.theme.DsotIcons

/** What can be done with the items of a list. Moving gets the new index. */
class ItemActions(
    val play: (ListItem, Int) -> Unit,
    val move: (ListItem, Int) -> Unit,
    val remove: (ListItem) -> Unit,
)

/** An item of a queue or playlist, all of the same height. It can be dragged by its handle. */
@Composable
fun ItemRow(
    item: ListItem,
    index: Int,
    count: Int,
    actions: ItemActions,
    modifier: Modifier = Modifier,
    isCurrent: Boolean = false,
) {
    val scheme = MaterialTheme.colorScheme
    var offset by remember { mutableFloatStateOf(0f) }
    var height by remember { mutableIntStateOf(1) }
    val isDragged = offset != 0f
    val color = if (isCurrent) scheme.secondaryContainer else scheme.surface
    Row(
        modifier.fillMaxWidth()
            .zIndex(if (isDragged) 1f else 0f)
            .graphicsLayer { translationY = offset }
            .onSizeChanged { height = maxOf(1, it.height) }
            .background(color)
            .semantics { selected = isCurrent },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(
            Modifier.weight(1f)
                .clickable(item.playable, onClickLabel = "Play") { actions.play(item, index) }
                .alpha(if (item.playable) 1f else 0.5f)
                .padding(horizontal = 16.dp, vertical = 8.dp),
        ) {
            Text(item.title, maxLines = 1, overflow = TextOverflow.Ellipsis)
            val about = listOfNotNull(item.artist, item.releaseTitle).joinToString(" · ")
            Text(
                about.ifEmpty { "Unknown artist" },
                style = MaterialTheme.typography.bodySmall,
                color = scheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        Muted(duration(item.durationMs))
        ItemMenu(item, index, count, actions)
        Icon(
            DsotIcons.Handle,
            null,
            Modifier
                .draggable(
                    rememberDraggableState { offset += it },
                    Orientation.Vertical,
                    onDragStopped = {
                        val target = (index + (offset / height).roundToInt()).coerceIn(0, count - 1)
                        offset = 0f
                        if (target != index) actions.move(item, target)
                    },
                )
                .padding(12.dp),
            tint = scheme.onSurfaceVariant,
        )
    }
}

@Composable
private fun ItemMenu(item: ListItem, index: Int, count: Int, actions: ItemActions) {
    var open by remember { mutableStateOf(false) }
    val choose = { action: () -> Unit ->
        open = false
        action()
    }
    Box {
        IconButton({ open = true }) { Icon(DsotIcons.More, "Change ${item.title}") }
        DropdownMenu(open, { open = false }) {
            DropdownMenuItem(
                { Text("Move up") },
                { choose { actions.move(item, index - 1) } },
                enabled = index > 0,
            )
            DropdownMenuItem(
                { Text("Move down") },
                { choose { actions.move(item, index + 1) } },
                enabled = index < count - 1,
            )
            DropdownMenuItem({ Text("Remove") }, { choose { actions.remove(item) } })
        }
    }
}
