package pt.davidpires.dsot.ui.library

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import pt.davidpires.dsot.ffi.Artist
import pt.davidpires.dsot.ffi.Release
import pt.davidpires.dsot.ffi.ReleaseDetails
import pt.davidpires.dsot.ffi.Track
import pt.davidpires.dsot.ui.common.Badge
import pt.davidpires.dsot.ui.common.ConfirmButton
import pt.davidpires.dsot.ui.common.Field
import pt.davidpires.dsot.ui.common.FormDialog
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.Loaded
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Page
import pt.davidpires.dsot.ui.common.Section
import pt.davidpires.dsot.ui.common.Wrapping
import pt.davidpires.dsot.ui.common.duration
import pt.davidpires.dsot.ui.common.valueOrNull
import pt.davidpires.dsot.ui.player.LocalPlayer
import pt.davidpires.dsot.ui.player.TrackInfo
import pt.davidpires.dsot.ui.theme.DsotIcons

@Composable
fun ArtistPane(model: LibraryViewModel, id: String, enrich: () -> Unit, close: () -> Unit) {
    val loaded by model.page.collectAsStateWithLifecycle()
    val expanded by model.expanded.collectAsStateWithLifecycle()
    // Until the artist that was chosen just now is there.
    val current = loaded.takeUnless { load ->
        load is Load.Ready && load.value?.details?.artist?.id != id
    }
    Loaded(current ?: Load.Loading, model::retry) { page ->
        if (page != null) ArtistContent(model, page, expanded.valueOrNull.orEmpty(), enrich, close)
    }
}

@Composable
private fun ArtistContent(
    model: LibraryViewModel,
    page: ArtistPage,
    expanded: Map<String, ReleaseDetails>,
    enrich: () -> Unit,
    close: () -> Unit,
) {
    val (artist, aliases, groups) = page.details
    Page {
        Text(artist.name, style = MaterialTheme.typography.headlineMedium)
        artist.disambiguation?.let { Muted(it) }
        if (aliases.isNotEmpty()) Muted("Also known as ${aliases.joinToString()}")
        ArtistActions(model, artist, enrich, close)
        if (groups.isEmpty()) Muted("No releases yet. Import one from the Catalog.")
        for (group in groups) {
            Section(null) {
                Wrapping {
                    Text(group.title, style = MaterialTheme.typography.titleMedium)
                    Badge(group.primaryType)
                }
                for (release in page.releases.filter { it.releaseGroupId == group.id }) {
                    ReleaseEntry(model, release, expanded[release.id])
                }
            }
        }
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
        val form = ArtistForm(
            artist.name,
            artist.sortName.orEmpty(),
            artist.disambiguation.orEmpty(),
        )
        ArtistDialog("Edit artist", form, { editing = false }) { model.update(artist.id, it) }
    }
    if (naming) AliasDialog({ naming = false }) { model.addAlias(artist.id, it) }
}

@Composable
private fun ReleaseEntry(model: LibraryViewModel, release: Release, details: ReleaseDetails?) {
    Column {
        Row(
            Modifier.fillMaxWidth()
                .clickable(onClickLabel = "Show tracks") { model.toggle(release.id) }
                .padding(vertical = 8.dp),
            Arrangement.spacedBy(12.dp),
            Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Text(release.title, style = MaterialTheme.typography.bodyLarge)
                val about = listOfNotNull(release.releaseDate, release.format, release.label)
                if (about.isNotEmpty()) Muted(about.joinToString(" · "))
            }
            Icon(if (details == null) DsotIcons.Expand else DsotIcons.Collapse, null)
        }
        if (details == null) return@Column
        if (details.tracks.isEmpty()) Muted("No tracks.")
        val hasDiscs = details.tracks.any { it.discNumber > 1u }
        for (track in details.tracks) TrackRow(track, details, hasDiscs)
        ConfirmButton(
            label = "Delete release",
            title = "Delete ${release.title}?",
            text = "The release disappears on all of your devices. Files are not deleted.",
            onConfirm = { model.deleteRelease(release.id) },
        )
    }
}

@Composable
private fun TrackRow(track: Track, release: ReleaseDetails, hasDiscs: Boolean) {
    val player = LocalPlayer.current
    Row(
        Modifier.fillMaxWidth().padding(vertical = 6.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Muted(if (hasDiscs) "${track.discNumber}.${track.position}" else "${track.position}")
        Column(Modifier.weight(1f)) {
            Text(track.title, style = MaterialTheme.typography.bodyMedium)
            track.artist?.let { Muted(it) }
        }
        Muted(duration(track.durationMs))
        val asset = track.playableAssetId
        if (player != null && asset != null) {
            val artist = track.artist ?: release.artist?.name
            val info = TrackInfo(track.title, artist, release.release.title)
            IconButton({ player.playAsset(asset, info) }) {
                Icon(DsotIcons.Play, "Play ${track.title}")
            }
        }
    }
}

@Composable
fun ArtistDialog(
    title: String,
    initial: ArtistForm,
    onDismiss: () -> Unit,
    onSubmit: (ArtistForm) -> Unit,
) {
    var name by rememberSaveable { mutableStateOf(initial.name) }
    var sortName by rememberSaveable { mutableStateOf(initial.sortName) }
    var disambiguation by rememberSaveable { mutableStateOf(initial.disambiguation) }
    val submit = {
        onDismiss()
        onSubmit(ArtistForm(name, sortName, disambiguation))
    }
    FormDialog(title, "Save", onDismiss, submit, enabled = name.isNotBlank()) {
        Field("Name", name, { name = it })
        Field("Sort name", sortName, { sortName = it }, placeholder = "Low, The")
        Field(
            "Disambiguation",
            disambiguation,
            { disambiguation = it },
            hint = "Tells artists with the same name apart.",
        )
    }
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
