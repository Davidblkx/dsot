package pt.davidpires.dsot.ui

import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.adaptive.ExperimentalMaterial3AdaptiveApi
import androidx.compose.material3.adaptive.WindowAdaptiveInfo
import androidx.compose.material3.adaptive.Posture
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.window.core.layout.WindowSizeClass
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import pt.davidpires.dsot.ui.common.ListDetail
import pt.davidpires.dsot.ui.common.paneDirective
import pt.davidpires.dsot.ui.theme.DsotTheme

/** Folds and unfolds while the list is shown. */
@OptIn(ExperimentalMaterial3AdaptiveApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(application = android.app.Application::class, qualifiers = "w673dp-h841dp")
class ListDetailTest {
    @get:Rule
    val compose = createComposeRule()
    private var width by mutableStateOf(0)

    @Before
    fun setUp() = compose.setContent {
        val info = WindowAdaptiveInfo(WindowSizeClass(width, 480), Posture())
        DsotTheme {
            ListDetail(
                nothing = "Nothing chosen",
                directive = paneDirective(info),
                list = { _, open -> TextButton({ open("one") }) { Text("Open one") } },
                hasHistory = true,
                detail = { id, open, close ->
                    Text("Detail of $id")
                    TextButton({ open("two") }) { Text("Open two") }
                    TextButton(close) { Text("Go back") }
                },
            )
        }
    }

    private fun resize(to: Int) {
        width = to
        compose.waitForIdle()
    }

    @Test
    fun `unfolding shows the second pane at once`() {
        compose.onNodeWithText("Nothing chosen").assertDoesNotExist()
        resize(600)
        compose.onNodeWithText("Nothing chosen").assertIsDisplayed()
        compose.onNodeWithText("Open one").assertIsDisplayed()
    }

    @Test
    fun `going back leads through the details`() {
        compose.onNodeWithText("Open one").performClick()
        compose.onNodeWithText("Open two").performClick()
        compose.onNodeWithText("Detail of two").assertIsDisplayed()
        compose.onNodeWithText("Go back").performClick()
        compose.onNodeWithText("Detail of one").assertIsDisplayed()
        compose.onNodeWithText("Go back").performClick()
        compose.onNodeWithText("Open one").assertIsDisplayed()
        compose.onNodeWithText("Detail of one").assertDoesNotExist()
    }

    @Test
    fun `what was chosen stays while folding and unfolding`() {
        resize(600)
        compose.onNodeWithText("Open one").performClick()
        compose.onNodeWithText("Detail of one").assertIsDisplayed()
        resize(0)
        compose.onNodeWithText("Detail of one").assertIsDisplayed()
        compose.onNodeWithText("Open one").assertDoesNotExist()
        resize(600)
        compose.onNodeWithText("Detail of one").assertIsDisplayed()
        compose.onNodeWithText("Open one").assertIsDisplayed()
    }
}
