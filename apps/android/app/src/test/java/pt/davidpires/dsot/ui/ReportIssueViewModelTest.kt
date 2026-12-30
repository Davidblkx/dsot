package pt.davidpires.dsot.ui

import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.advanceUntilIdle
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import pt.davidpires.dsot.ViewModelTest
import pt.davidpires.dsot.ffi.FfiCreateGitHubIssue
import pt.davidpires.dsot.ffi.FfiException
import pt.davidpires.dsot.ffi.FfiGitHubIssueKind
import pt.davidpires.dsot.ffi.FfiIssueContext
import pt.davidpires.dsot.ui.common.valueOrNull
import pt.davidpires.dsot.ui.report.Report
import pt.davidpires.dsot.ui.report.ReportIssueViewModel

@OptIn(ExperimentalCoroutinesApi::class)
class ReportIssueViewModelTest : ViewModelTest() {
    private val where = FfiIssueContext("android", "Inbox", "373x900 dp", "Android 16")

    @Test
    fun `an issue is created with its context`() = test({ ReportIssueViewModel(repository) }) { model ->
        watch(model.status)
        assertEquals("me/music", model.status.value.valueOrNull?.repo)
        model.send(where)
        advanceUntilIdle()
        assertTrue("it has no title yet", backend.reports.isEmpty())

        val report = Report("It broke", "When I tap", FfiGitHubIssueKind.BUG, attachLogs = true)
        model.edit { report }
        val changes = repository.changes.value
        model.send(where)
        model.send(where)
        advanceUntilIdle()
        val expected =
            FfiCreateGitHubIssue("It broke", "When I tap", FfiGitHubIssueKind.BUG, where, true)
        assertEquals("only once", listOf(expected), backend.reports)
        assertEquals("the library stays as it is", changes, repository.changes.value)
        assertEquals(42uL, model.report.value.created?.number)
        model.close()
        assertEquals(Report(), model.report.value)
    }

    @Test
    fun `a report is kept if it was not sent`() = test({ ReportIssueViewModel(repository) }) { model ->
        watch(model.status)
        model.edit { it.copy(title = "It broke") }
        backend.failure = FfiException.Upstream("GitHub: the token is wrong")
        model.send(where)
        advanceUntilIdle()
        assertEquals("GitHub: the token is wrong", model.report.value.error)
        model.close()
        assertEquals(Report("It broke"), model.report.value)
        assertFalse(model.busy.value)
    }

    @Test
    fun `logs are only asked for if there are some`() = test({ ReportIssueViewModel(repository) }) { model ->
        backend.github = backend.github.copy(logFileAvailable = false)
        watch(model.status)
        model.edit { it.copy(title = "It broke", attachLogs = true) }
        model.send(where)
        advanceUntilIdle()
        assertFalse(backend.reports.single().attachLogs)
    }
}
