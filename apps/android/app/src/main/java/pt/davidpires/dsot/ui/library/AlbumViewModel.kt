package pt.davidpires.dsot.ui.library

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import pt.davidpires.dsot.data.DsotBackend
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.ffi.Artist
import pt.davidpires.dsot.ffi.ArtistSummary
import pt.davidpires.dsot.ffi.Composer
import pt.davidpires.dsot.ffi.ReleaseDetails
import pt.davidpires.dsot.ffi.ReleaseGroup
import pt.davidpires.dsot.ffi.ReleaseGroupDetails
import pt.davidpires.dsot.ffi.ReleaseGroupPatch
import pt.davidpires.dsot.ui.common.DsotViewModel
import pt.davidpires.dsot.ui.common.Load

/** Whom an album can be linked to. */
data class People(val artists: List<ArtistSummary>, val composers: List<Composer>)

/** An album apart from its editions. */
data class AlbumFacts(
    val album: ReleaseGroup,
    val composers: List<Composer>,
    val contributors: List<Artist>,
)

/** What is typed and chosen in the dialog for an album. People are ids. */
data class AlbumForm(
    val title: String,
    val year: String,
    val type: String,
    val composers: List<String>,
    val contributors: List<String>,
) {
    constructor(facts: AlbumFacts) : this(
        facts.album.title,
        facts.album.firstReleaseYear?.toString().orEmpty(),
        facts.album.primaryType,
        facts.composers.map { it.id },
        facts.contributors.map { it.id },
    )

    val isValid: Boolean
        get() = title.isNotBlank() && (year.isBlank() || year.trim().toIntOrNull() in 1000..9999)
}

/** An edition of an album, or all of them to choose from. */
class AlbumViewModel(repository: DsotRepository) : DsotViewModel(repository) {
    private val releaseId = MutableStateFlow<String?>(null)
    private val albumId = MutableStateFlow<String?>(null)

    /** `null` until the chosen one is known. */
    val release: StateFlow<Load<ReleaseDetails?>> = loaded(releaseId) { id ->
        id?.let { repository.read { getRelease(id) } }
    }
    val album: StateFlow<Load<ReleaseGroupDetails?>> = loaded(albumId) { id ->
        id?.let { repository.read { getReleaseGroup(id) } }
    }
    val people: StateFlow<Load<People>> = loaded {
        repository.read { People(listArtists(), listComposers().map { it.composer }) }
    }

    fun showRelease(id: String) {
        releaseId.value = id
    }

    fun showAlbum(id: String) {
        albumId.value = id
    }

    /** `null` to have no default. */
    fun setDefault(albumId: String, releaseId: String?) = act {
        val patch =
            if (releaseId == null) ReleaseGroupPatch(clearDefaultRelease = true)
            else ReleaseGroupPatch(defaultReleaseId = releaseId)
        repository.write { updateReleaseGroup(albumId, patch) }
    }

    fun save(facts: AlbumFacts, form: AlbumForm) = act {
        repository.write { save(facts, form) }
    }

    fun deleteRelease(id: String, onDeleted: () -> Unit) = act {
        // First, so that it is not loaded again while it disappears.
        releaseId.value = null
        repository.write { deleteRelease(id) }
        onDeleted()
    }
}

/** Only what is different. */
private fun DsotBackend.save(facts: AlbumFacts, form: AlbumForm) {
    val (id, old) = facts.album.id to AlbumForm(facts)
    val year = form.year.trim().toIntOrNull()
    val patch = ReleaseGroupPatch(
        title = form.title.trim().takeIf { it != old.title },
        primaryType = form.type.takeIf { it != old.type },
        firstReleaseYear = year.takeIf { it != facts.album.firstReleaseYear },
        clearFirstReleaseYear = year == null && facts.album.firstReleaseYear != null,
    )
    if (patch != ReleaseGroupPatch()) updateReleaseGroup(id, patch)
    if (form.composers != old.composers) setAlbumComposers(id, form.composers)
    for (artist in form.contributors - old.contributors.toSet()) addAlbumContributor(id, artist)
    for (artist in old.contributors - form.contributors.toSet()) removeAlbumContributor(id, artist)
}
