package pt.davidpires.dsot.ui.library

import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.debounce
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.flow.update
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.ffi.ArtistDetails
import pt.davidpires.dsot.ffi.ArtistSummary
import pt.davidpires.dsot.ffi.Release
import pt.davidpires.dsot.ffi.ReleaseDetails
import pt.davidpires.dsot.ffi.SearchResults
import pt.davidpires.dsot.ui.common.DsotViewModel
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.orNothing

const val SEARCH_DELAY_MS = 250L

/** An artist with everything below, except for the tracks. */
data class ArtistPage(val details: ArtistDetails, val releases: List<Release>)

/** What is typed into the dialog for an artist. Empty text means nothing. */
data class ArtistForm(
    val name: String = "",
    val sortName: String = "",
    val disambiguation: String = "",
)

internal fun sortKey(artist: ArtistSummary) = (artist.sortName ?: artist.name).lowercase()

@OptIn(FlowPreview::class, ExperimentalCoroutinesApi::class)
class LibraryViewModel(repository: DsotRepository) : DsotViewModel(repository) {
    private val _query = MutableStateFlow("")
    private val selected = MutableStateFlow<String?>(null)
    private val _expanded = MutableStateFlow(emptySet<String>())
    private val _opened = Channel<String>(Channel.BUFFERED)

    val query: StateFlow<String> = _query.asStateFlow()

    /** Artists that should be shown, after a search result was chosen. */
    val opened: Flow<String> = _opened.receiveAsFlow()

    val artists: StateFlow<Load<List<ArtistSummary>>> = loaded {
        repository.read { listArtists() }.sortedBy(::sortKey)
    }

    /** `null` without a query. */
    val results: StateFlow<Load<SearchResults?>> =
        loaded(_query.map { it.trim() }.debounce { if (it.isEmpty()) 0 else SEARCH_DELAY_MS }) { text ->
            if (text.isEmpty()) null else repository.read { search(text) }
        }

    /** `null` until the selected artist is known. */
    val page: StateFlow<Load<ArtistPage?>> = loaded(selected) { id ->
        id?.let { repository.read { ArtistPage(getArtist(id), listReleases(artistId = id)) } }
    }

    /** Releases whose tracks are shown, by their id. */
    val expanded: StateFlow<Load<Map<String, ReleaseDetails>>> = loaded(_expanded) { ids ->
        // One that was deleted meanwhile must not hide the others.
        repository.read {
            val existing = listReleases().map { it.id }.toSet()
            ids.filter { it in existing }.associateWith { getRelease(it) }
        }
    }

    fun setQuery(text: String) {
        _query.value = text
    }

    fun show(artistId: String) {
        selected.value = artistId
    }

    /** Go on with [targetId] if the artist that is shown was merged into it. */
    fun merged(targetId: String, sourceIds: List<String>) {
        if (selected.value in sourceIds) _opened.trySend(targetId)
    }

    fun toggle(releaseId: String) =
        _expanded.update { if (releaseId in it) it - releaseId else it + releaseId }

    /** Show the artist of a release that was found, with its tracks. */
    fun openRelease(id: String) = act {
        val artist = repository.read { getRelease(id) }.artist
        if (artist == null) return@act say("The artist of this release was deleted.")
        _expanded.update { it + id }
        _opened.send(artist.id)
    }

    fun openReleaseGroup(id: String, artistId: String) = act {
        val releases = repository.read { listReleases(releaseGroupId = id) }
        _expanded.update { ids -> ids + releases.map { it.id } }
        _opened.send(artistId)
    }

    fun openRecording(id: String) {
        act {
            val found = repository.read { getRecording(id) }
            val release = found.releases.firstOrNull()
            val artist = release?.let { repository.read { getRelease(it.id) }.artist } ?: found.artist
                ?: return@act say("This recording is not on any release.")
            release?.let { known -> _expanded.update { it + known.id } }
            _opened.send(artist.id)
        }
    }

    fun create(form: ArtistForm) = act {
        val artist = repository.write {
            createArtist(form.name.trim(), form.sortName.orNothing(), form.disambiguation.orNothing())
        }
        _opened.send(artist.id)
    }

    fun update(id: String, form: ArtistForm) = act {
        repository.write {
            updateArtist(id, form.name.trim(), form.sortName.trim(), form.disambiguation.trim())
        }
    }

    fun addAlias(id: String, name: String) = act {
        repository.write { addArtistAlias(id, name.trim()) }
    }

    fun delete(id: String, onDeleted: () -> Unit) = act {
        // First, so that it is not loaded again while it disappears.
        selected.value = null
        repository.write { deleteArtist(id) }
        onDeleted()
    }

    fun deleteRelease(id: String) = act { repository.write { deleteRelease(id) } }
}
