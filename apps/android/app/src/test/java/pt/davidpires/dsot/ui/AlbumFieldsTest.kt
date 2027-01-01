package pt.davidpires.dsot.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import pt.davidpires.dsot.ffi.ArtistSummary
import pt.davidpires.dsot.ffi.Composer
import pt.davidpires.dsot.ffi.ReleaseGroup
import pt.davidpires.dsot.ui.library.AlbumFacts
import pt.davidpires.dsot.ui.library.AlbumFields
import pt.davidpires.dsot.ui.library.AlbumForm
import pt.davidpires.dsot.ui.library.People
import pt.davidpires.dsot.ui.theme.DsotTheme

/** Without its dialog, as Robolectric lays out text fields in dialogs forever. */
@RunWith(RobolectricTestRunner::class)
@Config(application = android.app.Application::class, qualifiers = "w373dp-h1400dp")
class AlbumFieldsTest {
    @get:Rule
    val compose = createComposeRule()

    @Test
    fun `people are found by name, and removed again`() {
        val album = ReleaseGroup("g", "low", "Trust", "album")
        val ravel = Composer("ravel", "Ravel", null, null)
        val facts = AlbumFacts(album, listOf(ravel), emptyList())
        val people = People(
            listOf(ArtistSummary("low", "Low", null, null, 1u), ArtistSummary("bjork", "Björk", null, null, 1u)),
            listOf(ravel, Composer("satie", "Satie", null, "pianist")),
        )
        var form by mutableStateOf(AlbumForm(facts))
        compose.setContent {
            DsotTheme { Column { AlbumFields(facts, people, form) { form = it } } }
        }
        compose.onNodeWithText("Live album").performClick()
        compose.onNode(hasSetTextAction() and hasText("Original year")).performTextInput("2002")
        compose.onNode(hasSetTextAction() and hasText("Add composer")).performTextInput("SAT")
        compose.onNodeWithText("Satie (pianist)").performClick()
        compose.onNodeWithContentDescription("Remove Ravel").performClick()
        // An album cannot have its own artist as a guest.
        compose.onNode(hasSetTextAction() and hasText("Add artist")).performTextInput("low")
        compose.onNodeWithText("Nobody else has this name in the library.").assertIsDisplayed()
        assertEquals(AlbumForm("Trust", "2002", "live", listOf("satie"), emptyList()), form)
    }
}
