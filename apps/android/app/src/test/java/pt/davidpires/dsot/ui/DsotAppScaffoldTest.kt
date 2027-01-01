package pt.davidpires.dsot.ui

import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.media3.common.Player
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import pt.davidpires.dsot.FakeDsotBackend
import pt.davidpires.dsot.FakePlayer
import pt.davidpires.dsot.Services
import pt.davidpires.dsot.data.AppearanceStore
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.data.LibraryTab
import pt.davidpires.dsot.ffi.Artist
import pt.davidpires.dsot.ffi.TaskStatus
import pt.davidpires.dsot.task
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
    private lateinit var player: FakePlayer
    private val repository = DsotRepository { backend }

    @Before
    fun setUp() {
        backend.config = """{"config":$CONFIG,"warnings":[]}"""
        val app = RuntimeEnvironment.getApplication()
        val services = Services(
            repository = repository,
            appearance = AppearanceStore(app.getSharedPreferences("test", 0)),
            copier = { null },
            imports = app.filesDir,
            log = app.filesDir.resolve("dsot.log"),
            connectPlayer = { FakePlayer().also { player = it } },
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
            "Queues" to "There are no other queues.",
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

    @Test
    @Config(qualifiers = OPEN)
    fun `settings that all devices share say so`() {
        backend.config =
            """{"config":$CONFIG,"warnings":[],"env_overridden_keys":["musicbrainz.contact"]}"""
        awaitText("Low")
        destination("Settings").performClick()
        awaitText("Appearance")
        // Playback, catalogs and GitHub.
        compose.onAllNodes(hasText("Synced across devices")).assertCountEquals(3)
        compose.onNodeWithText("synced value of musicbrainz.contact,", substring = true).assertExists()
    }

    @Test
    @Config(qualifiers = OPEN)
    fun `artists are shown as cards, and it is remembered`() {
        awaitText("Low")
        compose.onNodeWithContentDescription("Show as grid").performClick()
        awaitText("2 releases")
        row("Low").performClick()
        awaitText("Also known as Alias of Low")
        row("Björk").assertIsDisplayed()
        assertTrue(AppearanceStore(preferences).appearance.value.libraryGrid)
        compose.onNodeWithContentDescription("Show as list").performClick()
        compose.onNodeWithText("2 releases").assertDoesNotExist()
    }

    @Test
    @Config(qualifiers = CLOSED)
    fun `a track is played from its album, and the player stays on every screen`() {
        awaitText("Low")
        compose.onNodeWithContentDescription("Stop").assertDoesNotExist()
        row("Low").performClick()
        awaitText("Trust")
        row("Trust").performScrollTo().performClick()
        awaitText("Time Is the Diamond")
        compose.onNodeWithContentDescription("Play Time Is the Diamond").assertDoesNotExist()
        compose.onNodeWithContentDescription("Play Candy Girl").performScrollTo().performClick()
        awaitText("Fetching the file…")
        compose.runOnIdle { player.become(Player.STATE_READY) }
        awaitText("Low & Friends · Trust")
        assertEquals("Candy Girl", player.mediaMetadata.title.toString())
        destination("Devices").performClick()
        compose.onNodeWithContentDescription("Pause").performClick()
        compose.waitUntil(5_000) { !player.playWhenReady }
        compose.onNodeWithContentDescription("Position").assertIsDisplayed()
        compose.runOnIdle { player.fail("no device has this file") }
        awaitText("no device has this file")
        compose.onNodeWithContentDescription("Stop").performClick()
        compose.waitUntil(5_000) {
            compose.onAllNodes(hasContentDescription("Stop")).fetchSemanticsNodes().isEmpty()
        }
    }

    private val preferences = RuntimeEnvironment.getApplication().getSharedPreferences("test", 0)

    @Test
    @Config(qualifiers = CLOSED)
    fun `albums and composers are listed, and lead to each other`() {
        backend.composerLinks["trust-group"] = listOf("satie")
        awaitText("Low")
        destination("Composers").performClick()
        awaitText("1 album")
        compose.onNodeWithContentDescription("Add composer").assertIsDisplayed()
        destination("Albums").performClick()
        awaitText("Low · 2002")
        assertEquals(LibraryTab.Albums, AppearanceStore(preferences).appearance.value.libraryTab)
        compose.onNodeWithContentDescription("Add artist").assertDoesNotExist()
        row("Trust").performClick()
        awaitText("Composed by Satie")
        compose.onNodeWithText("Composed by Satie").performScrollTo().performClick()
        awaitText("Composer")
        row("Trust").assertIsDisplayed()
        compose.onNodeWithContentDescription("Back").performClick()
        awaitText("Composed by Satie")
        compose.onNodeWithText("Low").performScrollTo().performClick()
        awaitText("Also known as Alias of Low")
    }

    @Test
    @Config(qualifiers = OPEN)
    fun `another edition is created from a catalog and becomes the default`() {
        awaitText("Low")
        destination("Albums").performClick()
        awaitText("Low · 2002")
        row("Trust").performClick()
        awaitText("Create edition from catalog")
        compose.onNodeWithText("Create edition from catalog").performScrollTo().performClick()
        awaitText("2002-09-24  Trust")
        awaitText("Discogs did not answer: needs a token")
        compose.onNodeWithText("2002-09-24  Trust").performScrollTo().performClick()
        awaitText("1 track of 2 cannot be played.")
        compose.onNodeWithText("Plays nothing").performScrollTo().performClick()
        compose.onNode(hasText("1.2 Candy Girl (3:20)") and hasClickAction()).performClick()
        awaitText("chosen by you")
        compose.onNodeWithText("Create edition").performClick()
        awaitText("Editions (2)")
        assertTrue("createVirtualEdition trust [t1-recording, t2-recording] true" in backend.calls)
        compose.onNodeWithText("Plays the files of Trust").assertExists()
        compose.onNodeWithText("Create edition from catalog").assertDoesNotExist()
        compose.onNodeWithText("Set as default").performScrollTo().performClick()
        compose.waitUntil(5_000) { backend.groups[0].defaultReleaseId == "trust" }
    }

    @Test
    @Config(qualifiers = CLOSED)
    fun `recordings that were found can be played`() {
        awaitText("Low")
        compose.onNode(hasSetTextAction()).performTextInput("canada")
        awaitText("Recordings")
        compose.onNodeWithContentDescription("Play Canada").performClick()
        awaitTrack("Canada")
    }

    private fun awaitTrack(title: String) = compose.waitUntil(5_000) {
        // Answers of the library arrive on this thread.
        compose.waitForIdle()
        player.mediaMetadata.title == title
    }

    private fun button(text: String) = compose.onNode(hasText(text) and hasClickAction())

    @Test
    @Config(qualifiers = CLOSED)
    fun `an album is played, and its queue is changed and looped`() {
        awaitText("Low")
        destination("Albums").performClick()
        awaitText("Low · 2002")
        row("Trust").performClick()
        awaitText("Play album")
        compose.onNodeWithText("Play album").performScrollTo().performClick()
        awaitText("Fetching the file…")
        compose.runOnIdle { player.become(Player.STATE_READY) }
        compose.onNodeWithContentDescription("Next").performClick()
        compose.waitUntil(5_000) { player.seeks == listOf(Player.COMMAND_SEEK_TO_NEXT) }
        compose.onNodeWithContentDescription("Loop: off").performClick()
        compose.waitUntil(5_000) { hasDescription("Loop: the queue") }

        compose.onNodeWithContentDescription("More for Candy Girl").performScrollTo().performClick()
        compose.onNodeWithText("Play next").performClick()
        awaitText("\u201cCandy Girl\u201d plays next.")
        compose.onNodeWithContentDescription("Queue").performClick()
        awaitText("Saved queues")
        awaitText("Started on Fold · 4 tracks · 13:20")
        compose.onNodeWithText("Shuffle").performClick()
        compose.waitUntil(5_000) { backend.calls.any { it.startsWith("shuffleQueue") } }
        compose.onNodeWithContentDescription("Change Time Is the Diamond").performClick()
        compose.onNodeWithText("Remove").performClick()
        awaitText("Started on Fold · 3 tracks · 10:00")
    }

    private fun hasDescription(text: String) =
        compose.onAllNodes(hasContentDescription(text)).fetchSemanticsNodes().isNotEmpty()

    @Test
    @Config(qualifiers = CLOSED)
    fun `queues of other devices are resumed`() {
        val items = backend.createPlaylist("Mix", null, listOf("t1-recording", "t2-recording")).items
        backend.lists.put("far", "Laptop", "Evening", items, items[1].id)
        awaitText("Low")
        compose.onNodeWithContentDescription("Queues").performClick()
        awaitText("Evening")
        awaitText("Resume")
        button("Resume").performClick()
        awaitTrack("Candy Girl")
        awaitText("Started on Laptop · 2 tracks · 6:40")
        compose.onNodeWithText("There are no other queues.").assertIsDisplayed()
    }

    @Test
    @Config(qualifiers = OPEN)
    fun `playlists are filled from albums and played`() {
        backend.createPlaylist("Mix", "For the road", emptyList())
        awaitText("Low")
        row("Low").performClick()
        awaitText("Trust")
        row("Trust").performScrollTo().performClick()
        awaitText("Play album")
        compose.onNodeWithContentDescription("More for Trust").performScrollTo().performClick()
        compose.onNodeWithText("Add to playlist…").performClick()
        awaitText("0 tracks")
        button("Mix").performClick()
        awaitText("\u201cTrust\u201d was added to \u201cMix\u201d.")
        destination("Playlists").performScrollTo().performClick()
        awaitText("3 tracks · 10:00")
        compose.onNodeWithContentDescription("New playlist").assertIsDisplayed()
        row("Mix").performClick()
        awaitText("For the road")
        compose.onNodeWithText("Play playlist").performClick()
        awaitTrack("Canada")
        compose.onNodeWithContentDescription("Change Candy Girl").performClick()
        compose.onNodeWithText("Move up").performClick()
        compose.waitUntil(5_000) {
            backend.lists.playlists.values.first().items.first().title == "Candy Girl"
        }
        // The queue stays as it was.
        assertEquals("Canada", backend.activeQueue()!!.items.first().title)
    }

    @Test
    @Config(qualifiers = CLOSED)
    fun `running tasks are counted and shown`() {
        backend.tasks += listOf(task(2u), task(1u, TaskStatus.FAILED, "disk full"))
        compose.waitUntil(10_000) {
            compose.onAllNodes(hasContentDescription("Activity, 1 running"))
                .fetchSemanticsNodes().isNotEmpty()
        }
        compose.onNodeWithContentDescription("Activity, 1 running").performClick()
        awaitText("Scan 2")
        awaitText("disk full")
        compose.onNodeWithText("Cancel").performClick()
        awaitText("Stopping…")
        compose.onNodeWithText("Clear finished").performScrollTo().performClick()
        compose.waitUntil(5_000) { backend.tasks.size == 1 }
    }

    @Test
    @Config(qualifiers = OPEN)
    fun `duplicates are merged, and the library shows the artist that stays`() {
        runBlocking { repository.write { backend.artists += Artist("low2", "Low!", null, null) } }
        awaitText("Low!")
        row("Low!").performClick()
        awaitText("Also known as Alias of Low!")
        compose.onNodeWithContentDescription("Merge & enrich").performClick()
        awaitText("Review & merge")
        compose.onNodeWithText("Review & merge").performClick()
        awaitText("New aliases: Low!, Alias of Low!")
        compose.onNode(hasText("Merge") and hasClickAction()).performClick()
        awaitText("No artists look like the same one.")
        compose.onNodeWithContentDescription("Enrich Björk").performScrollTo().performClick()
        awaitText("MusicBrainz · slowcore band")
        compose.onNodeWithText("MusicBrainz · slowcore band").performScrollTo().performClick()
        awaitText("Apply")
        compose.onNodeWithText("Apply").performClick()
        compose.waitUntil(5_000) { backend.enriched.size == 1 }
        compose.onNodeWithContentDescription("Back to the library").performClick()
        awaitText("Also known as Alias of Low")
    }
}
