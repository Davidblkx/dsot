package pt.davidpires.dsot.ui.catalog

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.ffi.CatalogHit
import pt.davidpires.dsot.ffi.CatalogProvider
import pt.davidpires.dsot.ffi.CatalogSearchReport
import pt.davidpires.dsot.ui.common.DsotViewModel
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.attempt
import pt.davidpires.dsot.ui.common.orNothing
import pt.davidpires.dsot.ui.common.plural

data class CatalogForm(
    val title: String = "",
    val artist: String = "",
    /** All of them if `null`. */
    val provider: String? = null,
)

class CatalogViewModel(repository: DsotRepository) : DsotViewModel(repository) {
    private val _form = MutableStateFlow(CatalogForm())
    private val _report = MutableStateFlow<Load<CatalogSearchReport>?>(null)
    private val _imported = MutableStateFlow(emptySet<String>())

    val form: StateFlow<CatalogForm> = _form.asStateFlow()

    /** `null` before the first search. */
    val report: StateFlow<Load<CatalogSearchReport>?> = _report.asStateFlow()

    /** What was imported since the app was started, by its `releaseRef`. */
    val imported: StateFlow<Set<String>> = _imported.asStateFlow()

    val providers: StateFlow<Load<List<CatalogProvider>>> = loaded {
        repository.read { catalogProviders() }
    }

    fun edit(change: (CatalogForm) -> CatalogForm) = _form.update(change)

    fun search() {
        val form = _form.value
        val title = form.title.orNothing() ?: return
        act {
            _report.value = Load.Loading
            _report.value = attempt {
                repository.read { catalogSearch(title, form.artist.orNothing(), form.provider) }
            }
        }
    }

    fun import(hit: CatalogHit) = act {
        val done = repository.write { catalogImport(hit.releaseRef) }
        _imported.update { it + hit.releaseRef }
        val tracks = plural(done.trackCount, "track")
        say("Imported ${done.release.title} by ${done.artist.name} with $tracks")
    }
}
