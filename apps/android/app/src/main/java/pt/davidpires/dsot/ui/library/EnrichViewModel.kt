package pt.davidpires.dsot.ui.library

import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.ffi.ArtistDetails
import pt.davidpires.dsot.ffi.CatalogArtist
import pt.davidpires.dsot.ffi.CatalogArtistDetails
import pt.davidpires.dsot.ffi.CatalogArtistSearchReport
import pt.davidpires.dsot.ffi.CatalogProvider
import pt.davidpires.dsot.ffi.EnrichArtistRequest
import pt.davidpires.dsot.ui.common.DsotViewModel
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.attempt

enum class EnrichField(val label: String) {
    Name("Name"),
    SortName("Sort name"),
    Disambiguation("Disambiguation"),
    Mbid("MusicBrainz id"),
    Aliases("Aliases"),
    Source("Catalog id"),
}

/** A value of the catalog that differs from what the artist has. */
data class Suggestion(val field: EnrichField, val value: String, val replaces: String?)

data class EnrichState(
    val artist: ArtistDetails? = null,
    val query: String = "",
    /** `null` for all of them. */
    val provider: String? = null,
    val report: CatalogArtistSearchReport? = null,
    val found: CatalogArtistDetails? = null,
    val chosen: Set<EnrichField> = emptySet(),
    val isWorking: Boolean = false,
    val problem: String? = null,
) {
    val newAliases: List<String>
        get() {
            if (artist == null || found == null) return emptyList()
            val known = (artist.aliases + artist.artist.name).map(::folded).toMutableSet()
            return (listOf(found.name) + found.aliases).filter { known.add(folded(it)) }
        }

    val suggestions: List<Suggestion>
        get() {
            val (old, new) = (artist?.artist ?: return emptyList()) to (found ?: return emptyList())
            val values = listOf(
                Triple(EnrichField.Name, new.name, old.name),
                Triple(EnrichField.SortName, new.sortName, old.sortName),
                Triple(EnrichField.Disambiguation, new.disambiguation, old.disambiguation),
                Triple(EnrichField.Mbid, new.mbid, old.mbid),
                Triple(EnrichField.Aliases, newAliases.joinToString(), null),
                Triple(EnrichField.Source, "${new.provider}:${new.externalId}", null),
            )
            return values.mapNotNull { (field, value, current) ->
                value?.takeIf { it.isNotBlank() && it != current }
                    ?.let { Suggestion(field, it, current?.ifBlank { null }) }
            }
        }
}

class EnrichViewModel(repository: DsotRepository) : DsotViewModel(repository) {
    private val _state = MutableStateFlow(EnrichState())
    private var job: Job? = null

    val state: StateFlow<EnrichState> = _state.asStateFlow()
    val providers: StateFlow<Load<List<CatalogProvider>>> =
        loaded { repository.read { catalogProviders() } }

    /** Start over with an artist, and look for it. */
    fun open(id: String) {
        _state.value = EnrichState()
        work {
            val artist = repository.read { getArtist(id) }
            _state.update { it.copy(artist = artist, query = artist.artist.name) }
            find()
        }
    }

    fun setQuery(text: String) = _state.update { it.copy(query = text) }

    fun setProvider(name: String?) = _state.update { it.copy(provider = name) }

    fun search() = work { find() }

    /** Compare with what a catalog knows. Only empty fields are chosen at first. */
    fun compare(hit: CatalogArtist) = work {
        val found = repository.read { lookupCatalogArtist(hit.provider, hit.externalId) }
        _state.update { old ->
            val new = old.copy(found = found)
            val hasAliases = old.artist?.aliases.orEmpty().isNotEmpty()
            val empty = new.suggestions.filter {
                it.replaces == null && !(it.field == EnrichField.Aliases && hasAliases)
            }
            new.copy(chosen = empty.map { it.field }.toSet())
        }
    }

    fun back() = _state.update { it.copy(found = null) }

    fun choose(field: EnrichField, isChosen: Boolean) = _state.update {
        it.copy(chosen = if (isChosen) it.chosen + field else it.chosen - field)
    }

    fun apply(onSaved: () -> Unit) = work {
        val state = _state.value
        val id = state.artist?.artist?.id ?: return@work
        val values = state.suggestions.filter { it.field in state.chosen }.associate { it.field to it.value }
        val source = state.found.takeIf { EnrichField.Source in values }
        val request = EnrichArtistRequest(
            name = values[EnrichField.Name],
            sortName = values[EnrichField.SortName],
            disambiguation = values[EnrichField.Disambiguation],
            mbid = values[EnrichField.Mbid],
            addAliases = if (EnrichField.Aliases in values) state.newAliases else emptyList(),
            provider = source?.provider,
            externalId = source?.externalId,
        )
        repository.write { enrichArtist(id, request) }
        onSaved()
    }

    private suspend fun find() {
        _state.update { it.copy(report = null, found = null) }
        val (query, provider) = _state.value.let { it.query.trim() to it.provider }
        val report = repository.read { searchCatalogArtists(query, provider, null) }
        _state.update { it.copy(report = report) }
    }

    /** Catalogs can be slow, so the latest wish replaces the one before. */
    private fun work(action: suspend () -> Unit) {
        job?.cancel()
        _state.update { it.copy(isWorking = true, problem = null) }
        job = viewModelScope.launch {
            val problem = (attempt(action) as? Load.Failed)?.message
            _state.update { it.copy(isWorking = false, problem = problem) }
        }
    }
}
