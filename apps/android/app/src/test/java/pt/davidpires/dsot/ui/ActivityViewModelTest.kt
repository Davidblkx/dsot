package pt.davidpires.dsot.ui

import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runCurrent
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import pt.davidpires.dsot.ViewModelTest
import pt.davidpires.dsot.ffi.FfiException
import pt.davidpires.dsot.ffi.TaskStatus
import pt.davidpires.dsot.task
import pt.davidpires.dsot.ui.activity.ActivityViewModel
import pt.davidpires.dsot.ui.activity.BUSY_MS
import pt.davidpires.dsot.ui.activity.IDLE_MS
import pt.davidpires.dsot.ui.activity.facts
import pt.davidpires.dsot.ui.activity.progress

@OptIn(ExperimentalCoroutinesApi::class)
class ActivityViewModelTest : ViewModelTest() {
    private fun asked() = backend.calls.count { it == "tasks" }

    @Test
    fun `running tasks are followed closely`() = test({ ActivityViewModel(repository) }) { model ->
        val watching = launch { model.watch(isShown = false) }
        runCurrent()
        assertEquals(1, asked())
        backend.tasks += task(1u)
        advanceTimeBy(IDLE_MS - 1)
        assertEquals(1, asked())
        advanceTimeBy(2)
        assertEquals(listOf(1uL), model.tasks.value.map { it.id })
        advanceTimeBy(3 * BUSY_MS)
        assertEquals(5, asked())
        watching.cancel()
    }

    @Test
    fun `an open sheet is up to date, also after a failure`() =
        test({ ActivityViewModel(repository) }) { model ->
            backend.failure = FfiException.Unavailable("in use")
            val watching = launch { model.watch(isShown = true) }
            runCurrent()
            backend.failure = null
            backend.tasks += task(1u, TaskStatus.COMPLETED)
            advanceTimeBy(BUSY_MS + 1)
            assertEquals(1, model.tasks.value.size)
            watching.cancel()
        }

    @Test
    fun `tasks are cancelled and forgotten`() = test({ ActivityViewModel(repository) }) { model ->
        backend.tasks += listOf(task(2u), task(1u, TaskStatus.FAILED, "disk full"))
        model.cancel(2u)
        advanceUntilIdle()
        assertEquals(false, model.tasks.value.first().cancellable)
        model.clear()
        advanceUntilIdle()
        assertEquals(listOf(2uL), model.tasks.value.map { it.id })
        backend.failure = FfiException.Unavailable("in use")
        model.cancel(2u)
        advanceUntilIdle()
        assertEquals(listOf("in use"), messages)
    }

    @Test
    fun `progress is only shown if the end is known`() {
        val task = task(1u)
        assertEquals(0.25f, task.progress())
        assertNull(task.copy(total = null).progress())
        assertNull(task.copy(total = 0u).progress())
        assertEquals("1 / 4 files · 2.0 KiB · 0:02", facts(task, now = 3_000))
        assertEquals("1 files · 1:05", facts(task(1u, TaskStatus.COMPLETED).copy(total = null, bytesTransferred = null), 0))
    }
}
