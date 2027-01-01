package pt.davidpires.dsot.ui.library

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import pt.davidpires.dsot.Services
import pt.davidpires.dsot.ffi.Artist
import pt.davidpires.dsot.ffi.Release
import pt.davidpires.dsot.ffi.ReleaseDetails
import pt.davidpires.dsot.ffi.ReleaseGroup
import pt.davidpires.dsot.ffi.StartQueueRequest
import pt.davidpires.dsot.ffi.Track
import pt.davidpires.dsot.ui.common.Badge
import pt.davidpires.dsot.ui.common.ConfirmButton
import pt.davidpires.dsot.ui.common.EntryRow
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Page
import pt.davidpires.dsot.ui.common.Section
import pt.davidpires.dsot.ui.common.Wrapping
import pt.davidpires.dsot.ui.common.duration
import pt.davidpires.dsot.ui.player.LocalPlayer
import pt.davidpires.dsot.ui.queue.Chosen
import pt.davidpires.dsot.ui.queue.MoreButton
import pt.davidpires.dsot.ui.theme.DsotIcons

/** An edition of an album with its tracks. */
@Composable
fun ReleasePane(
    services: Services,
    model: AlbumViewModel,
    id: String,
    open: (String) -> Unit,
    close: () -> Unit,
) {
    val loaded by model.release.collectAsStateWithLifecycle()
    LaunchedEffect(id) { model.showRelease(id) }
    Shown(loaded, { it.release.id == id }, model::retry) { details ->
        Page {
            ReleaseHead(model, details, open)
            PlayActions(details)
            ReleaseActions(services, model, details, open, close)
            val album = details.releaseGroup
            if (album != null && details.editions.size > 1) {
                Editions(model, album, details.editions, id, open)
            }
            Section(null) {
                if (details.tracks.isEmpty()) Muted("No tracks.")
                val hasDiscs = details.tracks.any { it.discNumber > 1u }
                for (track in details.tracks) TrackRow(track, details, hasDiscs)
            }
        }
    }
}

/** All editions of an album, if it is not clear which one to open. */
@Composable
fun AlbumPane(model: AlbumViewModel, id: String, open: (String) -> Unit) {
    val loaded by model.album.collectAsStateWithLifecycle()
    LaunchedEffect(id) { model.showAlbum(id) }
    Shown(loaded, { it.releaseGroup.id == id }, model::retry) { details ->
        val album = details.releaseGroup
        Page {
            Text(album.title, style = MaterialTheme.typography.headlineMedium)
            Credits(AlbumFacts(album, details.composers, details.contributors), details.artist, open)
            EditAlbumButton(model, AlbumFacts(album, details.composers, details.contributors))
            if (details.releases.isEmpty()) {
                Muted("This album has no releases.")
            } else {
                if (details.effectiveReleaseId == null) {
                    Muted("Choose an edition. The default one opens right away from then on.")
                }
                Editions(model, album, details.releases, null, open)
            }
        }
    }
}

@Composable
private fun ReleaseHead(model: AlbumViewModel, details: ReleaseDetails, open: (String) -> Unit) {
    val release = details.release
    Text(release.title, style = MaterialTheme.typography.headlineMedium)
    val about = with(release) { listOfNotNull(releaseDate, country, format, label) }
    if (about.isNotEmpty()) Muted(about.joinToString(" · "))
    if (release.derivedFromReleaseId != null) VirtualBadge(details.derivedFrom, open)
    details.releaseGroup?.let { album ->
        val facts = AlbumFacts(album, details.composers, details.contributors)
        Credits(facts, details.artist, open)
        EditAlbumButton(model, facts)
    }
}

/** What is known about an album, whichever edition is shown. */
@Composable
private fun Credits(facts: AlbumFacts, artist: Artist?, open: (String) -> Unit) {
    val album = facts.album
    val about = listOfNotNull(
        album.firstReleaseYear?.let { "First released in $it" },
        notableType(album.primaryType),
    )
    if (about.isNotEmpty()) Muted(about.joinToString(" · "))
    Wrapping {
        artist?.let { LinkButton(it.name) { open(LibraryKind.Artist.key(it.id)) } }
        for (person in facts.contributors) {
            LinkButton("With ${person.name}") { open(LibraryKind.Artist.key(person.id)) }
        }
        for (person in facts.composers) {
            LinkButton("Composed by ${person.name}") { open(LibraryKind.Composer.key(person.id)) }
        }
    }
}

@Composable
private fun LinkButton(text: String, onClick: () -> Unit) = TextButton(onClick) { Text(text) }

@Composable
private fun VirtualBadge(source: Release?, open: (String) -> Unit) {
    Badge("Virtual edition", MaterialTheme.colorScheme.tertiary)
    if (source == null) {
        Muted("The release it was created from was deleted.")
    } else {
        LinkButton("Plays the files of ${source.title}") { open(LibraryKind.Release.key(source.id)) }
    }
}

@Composable
private fun EditAlbumButton(model: AlbumViewModel, facts: AlbumFacts) {
    var editing by rememberSaveable { mutableStateOf(false) }
    val busy by model.busy.collectAsStateWithLifecycle()
    TextButton({ editing = true }, enabled = !busy) { Text("Edit album") }
    if (editing) AlbumDialog(model, facts) { editing = false }
}

@Composable
private fun PlayActions(details: ReleaseDetails) {
    val player = LocalPlayer.current ?: return
    if (details.tracks.none { it.playableAssetId != null }) return
    val release = details.release
    Row(Modifier, Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
        Button({ player.start(StartQueueRequest(releaseId = release.id), release.title) }) {
            Text("Play album")
        }
        MoreButton(Chosen(release.title, details.tracks.map { it.recordingId }))
    }
}

@Composable
private fun ReleaseActions(
    services: Services,
    model: AlbumViewModel,
    details: ReleaseDetails,
    open: (String) -> Unit,
    close: () -> Unit,
) {
    var creating by rememberSaveable { mutableStateOf(false) }
    val release = details.release
    Wrapping {
        // A virtual edition has no files to create others from.
        if (release.derivedFromReleaseId == null && details.releaseGroup != null) {
            TextButton({ creating = true }) { Text("Create edition from catalog") }
        }
        ConfirmButton(
            label = "Delete release",
            title = "Delete ${release.title}?",
            text = "The release disappears on all of your devices. Files are not deleted.",
            onConfirm = { model.deleteRelease(release.id, close) },
        )
    }
    if (creating) {
        VirtualEditionDialog(services, release.id, { creating = false }) { id ->
            creating = false
            open(LibraryKind.Release.key(id))
        }
    }
}

@Composable
private fun Editions(
    model: AlbumViewModel,
    album: ReleaseGroup,
    editions: List<Release>,
    current: String?,
    open: (String) -> Unit,
) {
    val busy by model.busy.collectAsStateWithLifecycle()
    Section("Editions (${editions.size})") {
        for (edition in editions) {
            val isDefault = edition.id == album.defaultReleaseId
            val about = listOfNotNull(
                edition.title.takeIf { it != edition.editionName },
                "Virtual edition".takeIf { edition.derivedFromReleaseId != null },
                "Default".takeIf { isDefault },
            )
            Column {
                EntryRow(
                    edition.editionName,
                    about.joinToString(" · ").ifEmpty { null },
                    edition.id == current,
                ) {
                    if (edition.id != current) open(LibraryKind.Release.key(edition.id))
                }
                val wanted = edition.id.takeUnless { isDefault }
                TextButton({ model.setDefault(album.id, wanted) }, enabled = !busy) {
                    Text(if (isDefault) "Clear default" else "Set as default")
                }
            }
        }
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
        if (player != null && track.playableAssetId != null) {
            // The whole release, from here on.
            val request = StartQueueRequest(
                releaseId = release.release.id,
                startRecordingId = track.recordingId,
            )
            IconButton({ player.start(request, track.title) }) {
                Icon(DsotIcons.Play, "Play ${track.title}")
            }
        }
        MoreButton(Chosen(track.title, listOf(track.recordingId)))
    }
}

