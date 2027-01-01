package pt.davidpires.dsot.ui.library

import androidx.compose.foundation.layout.Column
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import pt.davidpires.dsot.ffi.AlbumSummary
import pt.davidpires.dsot.ffi.Artist
import pt.davidpires.dsot.ffi.ArtistDetails
import pt.davidpires.dsot.ui.common.ConfirmButton
import pt.davidpires.dsot.ui.common.EntryRow
import pt.davidpires.dsot.ui.common.Field
import pt.davidpires.dsot.ui.common.FormDialog
import pt.davidpires.dsot.ui.common.Heading
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Page
import pt.davidpires.dsot.ui.common.Wrapping

@Composable
fun ArtistPane(
    model: LibraryViewModel,
    id: String,
    enrich: () -> Unit,
    open: (String) -> Unit,
    close: () -> Unit,
) {
    val loaded by model.page.collectAsStateWithLifecycle()
    Shown(loaded, { it.artist.id == id }, model::retry) { page ->
        ArtistContent(model, page, enrich, open, close)
    }
}

@Composable
private fun ArtistContent(
    model: LibraryViewModel,
    page: ArtistDetails,
    enrich: () -> Unit,
    open: (String) -> Unit,
    close: () -> Unit,
) {
    val artist = page.artist
    Page {
        Text(artist.name, style = MaterialTheme.typography.headlineMedium)
        artist.disambiguation?.let { Muted(it) }
        if (page.aliases.isNotEmpty()) Muted("Also known as ${page.aliases.joinToString()}")
        ArtistActions(model, artist, enrich, close)
        val sections = with(page.discography) {
            listOf(
                "Albums" to albums,
                "Live Albums" to liveAlbums,
                "EPs & Singles" to epsAndSingles,
                "Compilations & Soundtracks" to compilationsAndSoundtracks,
            )
        }
        for ((title, albums) in sections) AlbumSection(title, albums, open, withArtist = false)
        AlbumSection("Appears On", page.discography.appearsOn, open)
        if (sections.all { it.second.isEmpty() } && page.discography.appearsOn.isEmpty()) {
            Muted("No albums yet. Import one from the Catalog.")
        }
    }
}

/** Nothing at all if there are no albums. */
@Composable
fun AlbumSection(
    title: String,
    albums: List<AlbumSummary>,
    open: (String) -> Unit,
    withArtist: Boolean = true,
) {
    if (albums.isEmpty()) return
    Column {
        Heading(title)
        for (album in albums) EntryRow(album.title, album.about(withArtist)) { open(album.key) }
    }
}

@Composable
private fun ArtistActions(
    model: LibraryViewModel,
    artist: Artist,
    enrich: () -> Unit,
    close: () -> Unit,
) {
    var editing by rememberSaveable { mutableStateOf(false) }
    var naming by rememberSaveable { mutableStateOf(false) }
    val busy by model.busy.collectAsStateWithLifecycle()
    Wrapping {
        TextButton({ editing = true }) { Text("Edit") }
        TextButton({ naming = true }) { Text("Add alias") }
        TextButton(enrich) { Text("Enrich from catalog") }
        ConfirmButton(
            label = "Delete",
            title = "Delete ${artist.name}?",
            text = "The artist disappears on all of your devices. Files are not deleted.",
            onConfirm = { model.delete(artist.id, close) },
            enabled = !busy,
        )
    }
    if (editing) {
        val form = PersonForm(
            artist.name,
            artist.sortName.orEmpty(),
            artist.disambiguation.orEmpty(),
        )
        PersonDialog("Edit artist", form, { editing = false }) { model.update(artist.id, it) }
    }
    if (naming) AliasDialog({ naming = false }) { model.addAlias(artist.id, it) }
}

@Composable
private fun AliasDialog(onDismiss: () -> Unit, onSubmit: (String) -> Unit) {
    var name by rememberSaveable { mutableStateOf("") }
    val submit = {
        onDismiss()
        onSubmit(name)
    }
    FormDialog("Add alias", "Add", onDismiss, submit, enabled = name.isNotBlank()) {
        Field("Other name", name, { name = it }, hint = "The artist is found by it as well.")
    }
}
