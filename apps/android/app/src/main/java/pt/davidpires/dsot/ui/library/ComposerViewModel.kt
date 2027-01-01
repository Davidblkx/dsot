package pt.davidpires.dsot.ui.library

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.ffi.ComposerDetails
import pt.davidpires.dsot.ui.common.DsotViewModel
import pt.davidpires.dsot.ui.common.Load

class ComposerViewModel(repository: DsotRepository) : DsotViewModel(repository) {
    private val selected = MutableStateFlow<String?>(null)

    /** `null` until the chosen one is known. */
    val composer: StateFlow<Load<ComposerDetails?>> = loaded(selected) { id ->
        id?.let { repository.read { getComposer(id) } }
    }

    fun show(id: String) {
        selected.value = id
    }

    fun update(id: String, form: PersonForm) = act {
        repository.write {
            updateComposer(id, form.name.trim(), form.sortName.trim(), form.disambiguation.trim())
        }
    }

    fun delete(id: String, onDeleted: () -> Unit) = act {
        // First, so that it is not loaded again while it disappears.
        selected.value = null
        repository.write { deleteComposer(id) }
        onDeleted()
    }
}
