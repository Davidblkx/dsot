package pt.davidpires.dsot.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import pt.davidpires.dsot.FakeDsotBackend
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.ffi.FfiGitHubIssueKind
import pt.davidpires.dsot.ui.report.Report
import pt.davidpires.dsot.ui.report.ReportForm
import pt.davidpires.dsot.ui.report.ReportIssueViewModel
import pt.davidpires.dsot.ui.report.issueContext

/** Without its dialog, as Robolectric lays out text fields in dialogs forever. */
@RunWith(RobolectricTestRunner::class)
@Config(application = android.app.Application::class, qualifiers = "w373dp-h900dp")
class ReportFormTest {
    @get:Rule
    val compose = createComposeRule()

    private val backend = FakeDsotBackend()
    private val model = ReportIssueViewModel(DsotRepository { backend })

    private fun show() = compose.setContent {
        val report by model.report.collectAsState()
        Column { ReportForm(model, report, backend.github, issueContext("Inbox")) }
    }

    private fun field(name: String) = compose.onNode(hasText(name) and hasSetTextAction())

    @Test
    fun `the form fills in a report and shows its context`() {
        show()
        field("Title").performTextInput("It broke")
        field("Description").performTextInput("When I tap")
        compose.onNodeWithText("Feature request").performClick()
        compose.onNodeWithText("Attach recent logs", substring = true).performClick()
        val expected = Report("It broke", "When I tap", FfiGitHubIssueKind.ENHANCEMENT, true)
        compose.runOnIdle { assertEquals(expected, model.report.value) }
        compose.onNodeWithText("Inbox · 373x900 dp · Android", substring = true).assertIsDisplayed()
    }

    @Test
    fun `logs are not offered without a log file`() {
        backend.github = backend.github.copy(logFileAvailable = false)
        show()
        compose.onNodeWithText("Attach recent logs", substring = true).assertDoesNotExist()
    }
}
