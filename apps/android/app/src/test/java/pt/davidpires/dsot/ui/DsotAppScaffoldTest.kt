package pt.davidpires.dsot.ui

import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import pt.davidpires.dsot.FakeDsotBackend
import pt.davidpires.dsot.Services
import pt.davidpires.dsot.data.AppearanceStore
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.ui.settings.CONFIG
import pt.davidpires.dsot.ui.theme.DsotTheme

/** The outer and inner screen of a Z Fold. */
private const val CLOSED = "w373dp-h900dp"
private const val OPEN = "w673dp-h841dp"

@RunWith(RobolectricTestRunner::class)
@Config(application = android.app.Application::class)
class DsotAppScaffoldTest {
    @get:Rule
    val compose = createComposeRule()

    private val backend = FakeDsotBackend()

    @Before
    fun setUp() {
        backend.config = """{"config":$CONFIG,"warnings":[]}"""
        val app = RuntimeEnvironment.getApplication()
        val services = Services(
            repository = DsotRepository { backend },
            appearance = AppearanceStore(app.getSharedPreferences("test", 0)),
            copier = { null },
            imports = app.filesDir,
            log = app.filesDir.resolve("dsot.log"),
        )
        compose.setContent { DsotTheme { DsotAppScaffold(services) } }
    }

    private fun destination(name: String) =
        compose.onNode(hasText(name) and SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Tab))

    private fun row(name: String) = compose.onNode(hasText(name) and hasClickAction())

    private fun awaitText(text: String) = compose.waitUntil(5_000) {
        compose.onAllNodes(hasText(text)).fetchSemanticsNodes().isNotEmpty()
    }

    @Test
    @Config(qualifiers = CLOSED)
    fun `a narrow screen shows one pane at a time and settings at the top`() {
        awaitText("Low")
        // Otherwise the keyboard would open with the app.
        compose.onNode(hasSetTextAction()).assertIsNotFocused()
        destination("Settings").assertDoesNotExist()
        row("Low").performClick()
        awaitText("Also known as Alias of Low")
        row("Björk").assertDoesNotExist()
        compose.onNodeWithContentDescription("Back").performClick()
        awaitText("Björk")
        compose.onNodeWithContentDescription("Settings").performClick()
        awaitText("Appearance")
    }

    @Test
    @Config(qualifiers = OPEN)
    fun `an unfolded screen shows the list next to the artist`() {
        awaitText("Low")
        destination("Library").assertIsSelected()
        compose.onNodeWithText("Choose an artist.").assertIsDisplayed()
        row("Low").performClick()
        awaitText("Also known as Alias of Low")
        row("Björk").assertIsDisplayed()
        compose.onNodeWithContentDescription("Back").assertDoesNotExist()
    }

    @Test
    @Config(qualifiers = OPEN)
    fun `every destination opens, and the library is as it was afterwards`() {
        awaitText("Low")
        row("Low").performClick()
        awaitText("Also known as Alias of Low")
        val texts = mapOf(
            "Catalog" to "Artist (optional)",
            "Inbox" to "Buy tickets",
            "Storage" to "not mounted",
            "Devices" to "Laptop",
            "Settings" to "Appearance",
        )
        for ((name, text) in texts) {
            destination(name).performClick()
            awaitText(text)
        }
        // Choices are labeled chips and not fields.
        compose.onNode(hasText("debug") and hasSetTextAction()).assertDoesNotExist()
        destination("Library").performClick()
        awaitText("Also known as Alias of Low")
    }

    @Test
    @Config(qualifiers = OPEN)
    fun `a missing token leads to the settings`() {
        backend.github = backend.github.copy(configured = false)
        awaitText("Low")
        compose.onNodeWithContentDescription("Report an issue").performClick()
        awaitText("Open settings")
        compose.onNode(hasText("Title")).assertDoesNotExist()
        compose.onNodeWithText("Open settings").performClick()
        awaitText("GitHub token")
        destination("Settings").assertIsSelected()
    }
}
