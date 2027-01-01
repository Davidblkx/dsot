package pt.davidpires.dsot.ui.playlist

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import pt.davidpires.dsot.data.DsotBackend
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.ffi.PlaylistDetails
import pt.davidpires.dsot.ffi.PlaylistSummary
import pt.davidpires.dsot.ui.common.DsotViewModel
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.orNothing

/** What is typed into the dialog for a playlist. */
data class PlaylistForm(val name: String = "", val description: String = "")

class PlaylistViewModel(repository: DsotRepository) : DsotViewModel(repository) {
    private val selected = MutableStateFlow<String?>(null)

    val playlists: StateFlow<Load<List<PlaylistSummary>>> = loaded {
        repository.read { listPlaylists() }
    }

    /** `null` until the chosen one is known. */
    val playlist: StateFlow<Load<PlaylistDetails?>> = loaded(selected) { id ->
        id?.let { repository.read { getPlaylist(id) } }
    }

    fun show(id: String) {
        selected.value = id
    }

    fun create(form: PlaylistForm, onCreated: (String) -> Unit) = act {
        val created = repository.write {
            createPlaylist(form.name.trim(), form.description.orNothing(), emptyList())
        }
        onCreated(created.playlist.id)
    }

    private fun change(action: DsotBackend.() -> Unit) = act { repository.write(action) }

    fun update(id: String, form: PlaylistForm) =
        change { updatePlaylist(id, form.name.trim(), form.description.trim()) }

    fun move(id: String, itemId: String, index: Int) =
        change { reorderPlaylistItem(id, itemId, index.toUInt()) }

    fun remove(id: String, itemId: String) = change { removePlaylistItem(id, itemId) }

    fun duplicate(id: String, onCreated: (String) -> Unit) = act {
        onCreated(repository.write { duplicatePlaylist(id, null) }.playlist.id)
    }

    fun delete(id: String, onDeleted: () -> Unit) = act {
        // First, so that it is not loaded again while it disappears.
        selected.value = null
        repository.write { deletePlaylist(id) }
        onDeleted()
    }
}
