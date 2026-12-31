package pt.davidpires.dsot.ui.activity

import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.ffi.TaskInfo
import pt.davidpires.dsot.ffi.TaskStatus
import pt.davidpires.dsot.ui.common.DsotViewModel
import pt.davidpires.dsot.ui.common.attempt

const val BUSY_MS = 1_000L

/** Often enough to notice work that DSOT starts by itself. */
const val IDLE_MS = 3_000L

val TaskInfo.isRunning: Boolean get() = status == TaskStatus.RUNNING

class ActivityViewModel(repository: DsotRepository) : DsotViewModel(repository) {
    private val _tasks = MutableStateFlow(emptyList<TaskInfo>())

    /** Running ones, then finished ones, the latest first. */
    val tasks: StateFlow<List<TaskInfo>> = _tasks.asStateFlow()

    /** Never ends. More often if somebody looks at the tasks, or if there are running ones. */
    suspend fun watch(isShown: Boolean) {
        while (true) {
            // Why the library cannot be opened is told by the screens.
            attempt { refresh() }
            delay(if (isShown || _tasks.value.any(TaskInfo::isRunning)) BUSY_MS else IDLE_MS)
        }
    }

    fun cancel(id: ULong) = act {
        repository.read { cancelTask(id) }
        refresh()
    }

    fun clear() = act {
        repository.read { clearFinishedTasks() }
        refresh()
    }

    private suspend fun refresh() {
        _tasks.value = repository.read { tasks() }
    }
}
