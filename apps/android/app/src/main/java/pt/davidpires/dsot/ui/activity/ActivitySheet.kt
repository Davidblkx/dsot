package pt.davidpires.dsot.ui.activity

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.delay
import pt.davidpires.dsot.ffi.TaskInfo
import pt.davidpires.dsot.ffi.TaskStatus
import pt.davidpires.dsot.ui.common.Badge
import pt.davidpires.dsot.ui.common.Heading
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Section
import pt.davidpires.dsot.ui.common.bytes
import pt.davidpires.dsot.ui.common.duration
import pt.davidpires.dsot.ui.common.moment

/** Keeps the tasks up to date while the app can be seen. */
@Composable
fun WatchActivity(model: ActivityViewModel, isShown: Boolean) {
    val owner = LocalLifecycleOwner.current
    LaunchedEffect(model, owner, isShown) {
        owner.repeatOnLifecycle(Lifecycle.State.STARTED) { model.watch(isShown) }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ActivitySheet(model: ActivityViewModel, onDismiss: () -> Unit) {
    ModalBottomSheet(onDismiss, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        ActivityContent(model)
    }
}

@Composable
internal fun ActivityContent(model: ActivityViewModel) {
    val tasks by model.tasks.collectAsStateWithLifecycle()
    val busy by model.busy.collectAsStateWithLifecycle()
    var problem by remember { mutableStateOf<String?>(null) }
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(model) { model.messages.collect { problem = it } }
    LaunchedEffect(Unit) {
        while (true) {
            delay(BUSY_MS)
            now = System.currentTimeMillis()
        }
    }
    val (running, finished) = tasks.partition(TaskInfo::isRunning)
    Column(
        Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(16.dp),
        Arrangement.spacedBy(12.dp),
    ) {
        Text("Activity", style = MaterialTheme.typography.titleLarge)
        problem?.let { Text(it, color = MaterialTheme.colorScheme.error) }
        if (tasks.isEmpty()) {
            Muted("Nothing happened since DSOT was started. Scans, imports, syncs and mirroring show up here.")
        }
        for (task in running) RunningTask(task, now, !busy) { model.cancel(task.id) }
        if (finished.isNotEmpty()) {
            Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
                Heading("Recent")
                TextButton({ model.clear() }, enabled = !busy) { Text("Clear finished") }
            }
        }
        for (task in finished) FinishedTask(task)
    }
}

@Composable
private fun RunningTask(task: TaskInfo, now: Long, enabled: Boolean, onCancel: () -> Unit) {
    Section(null) {
        Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
            Heading(task.title, Modifier.weight(1f))
            TextButton(onCancel, enabled = enabled && task.cancellable) {
                Text(if (task.cancellable) "Cancel" else "Stopping…")
            }
        }
        val progress = task.progress()
        if (progress == null) {
            LinearProgressIndicator(Modifier.fillMaxWidth())
        } else {
            LinearProgressIndicator({ progress }, Modifier.fillMaxWidth())
        }
        Muted(facts(task, now))
        task.detail?.let { Muted(it) }
    }
}

@Composable
private fun FinishedTask(task: TaskInfo) {
    val scheme = MaterialTheme.colorScheme
    val (label, color) = when (task.status) {
        TaskStatus.FAILED -> "Failed" to scheme.error
        TaskStatus.CANCELLED -> "Cancelled" to scheme.onSurfaceVariant
        TaskStatus.COMPLETED, TaskStatus.RUNNING -> "Completed" to scheme.primary
    }
    Section(null) {
        Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
            Heading(task.title, Modifier.weight(1f))
            Badge(label, color)
        }
        Muted("${moment(task.finishedAtMs)} · ${facts(task, 0)}")
        task.detail?.let { Muted(it) }
        task.error?.let { Text(it, color = scheme.error) }
    }
}

/** `null` if the end is not known. */
internal fun TaskInfo.progress(): Float? =
    total?.takeIf { it > 0u }?.let { (completed.toDouble() / it.toDouble()).toFloat().coerceAtMost(1f) }

internal fun facts(task: TaskInfo, now: Long): String {
    val count = task.total?.let { "${task.completed} / $it" } ?: "${task.completed}"
    val elapsed = ((task.finishedAtMs ?: now) - task.startedAtMs).coerceAtLeast(0)
    return listOfNotNull(
        "$count ${task.unit}",
        task.bytesTransferred?.let(::bytes),
        duration(elapsed.toULong()),
    ).joinToString(" · ")
}
