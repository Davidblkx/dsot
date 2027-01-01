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
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.ffi.AlbumSummary
import pt.davidpires.dsot.ffi.ArtistDetails
import pt.davidpires.dsot.ffi.ArtistSummary
import pt.davidpires.dsot.ffi.ComposerSummary
import pt.davidpires.dsot.ffi.SearchResults
import pt.davidpires.dsot.ui.common.DsotViewModel
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.orNothing

const val SEARCH_DELAY_MS = 250L

/** What is typed into the dialog for an artist or composer. Empty text means nothing. */
data class PersonForm(
    val name: String = "",
    val sortName: String = "",
    val disambiguation: String = "",
)

internal fun sortKey(artist: ArtistSummary) = (artist.sortName ?: artist.name).lowercase()

@OptIn(FlowPreview::class, ExperimentalCoroutinesApi::class)
class LibraryViewModel(repository: DsotRepository) : DsotViewModel(repository) {
    private val _query = MutableStateFlow("")
    private val selected = MutableStateFlow<String?>(null)
    private val _order = MutableStateFlow(AlbumOrder.Title)
    private val _opened = Channel<String>(Channel.BUFFERED)

    val query: StateFlow<String> = _query.asStateFlow()

    val order: StateFlow<AlbumOrder> = _order.asStateFlow()

    /** Keys of what should be shown, see [LibraryKind]. */
    val opened: Flow<String> = _opened.receiveAsFlow()

    val artists: StateFlow<Load<List<ArtistSummary>>> = loaded {
        repository.read { listArtists() }.sortedBy(::sortKey)
    }

    val albums: StateFlow<Load<List<AlbumSummary>>> = loaded { repository.read { listAlbums() } }

    val composers: StateFlow<Load<List<ComposerSummary>>> = loaded {
        repository.read { listComposers() }
            .sortedBy { (it.composer.sortName ?: it.composer.name).lowercase() }
    }

    /** `null` without a query. */
    val results: StateFlow<Load<SearchResults?>> =
        loaded(_query.map { it.trim() }.debounce { if (it.isEmpty()) 0 else SEARCH_DELAY_MS }) { text ->
            if (text.isEmpty()) null else repository.read { search(text) }
        }

    /** `null` until the selected artist is known. */
    val page: StateFlow<Load<ArtistDetails?>> = loaded(selected) { id ->
        id?.let { repository.read { getArtist(id) } }
    }

    fun setQuery(text: String) {
        _query.value = text
    }

    fun setOrder(order: AlbumOrder) {
        _order.value = order
    }

    /** Show what has this key. */
    fun open(key: String) {
        _opened.trySend(key)
    }

    fun show(artistId: String) {
        selected.value = artistId
    }

    /** Go on with [targetId] if the artist that is shown was merged into it. */
    fun merged(targetId: String, sourceIds: List<String>) {
        if (selected.value in sourceIds) _opened.trySend(LibraryKind.Artist.key(targetId))
    }

    /** Show an album that was found, whose editions are not known yet. */
    fun openAlbum(id: String) = act {
        val album = repository.read { getReleaseGroup(id) }
        _opened.send(albumKey(id, album.effectiveReleaseId))
    }

    /** Show a release with this recording, or else its artist. */
    fun openRecording(id: String) {
        act {
            val found = repository.read { getRecording(id) }
            val release = found.releases.firstOrNull()?.let { LibraryKind.Release.key(it.id) }
            val key = release ?: found.artist?.let { LibraryKind.Artist.key(it.id) }
                ?: return@act say("This recording is not on any release.")
            _opened.send(key)
        }
    }

    fun createComposer(form: PersonForm) = act {
        val composer = repository.write {
            createComposer(form.name.trim(), form.sortName.orNothing(), form.disambiguation.orNothing())
        }
        _opened.send(LibraryKind.Composer.key(composer.id))
    }

    fun create(form: PersonForm) = act {
        val artist = repository.write {
            createArtist(form.name.trim(), form.sortName.orNothing(), form.disambiguation.orNothing())
        }
        _opened.send(LibraryKind.Artist.key(artist.id))
    }

    fun update(id: String, form: PersonForm) = act {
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
}
