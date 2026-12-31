package pt.davidpires.dsot.ui.library

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.ffi.ArtistDetails
import pt.davidpires.dsot.ffi.ArtistSummary
import pt.davidpires.dsot.ffi.DuplicateArtistGroup
import pt.davidpires.dsot.ui.common.DsotViewModel
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.attempt
import pt.davidpires.dsot.ui.common.plural

/** What is about to be merged. */
data class MergeReview(
    val artists: List<ArtistSummary>,
    private val details: Map<String, ArtistDetails>,
    /** The one that stays. */
    val targetId: String = artists.first().id,
    val included: Set<String> = artists.map { it.id }.toSet(),
    val problem: String? = null,
) {
    val sourceIds: List<String> = artists.map { it.id }.filter { it in included && it != targetId }
    val canMerge: Boolean = targetId in included && sourceIds.isNotEmpty()
    val target: ArtistSummary get() = artists.first { it.id == targetId }
    val releaseCount: UInt get() = artists.filter { it.id in included }.sumOf { it.releaseCount }

    /** Names that the remaining artist does not have yet. */
    val newAliases: List<String>
        get() {
            val names = { id: String -> details[id]?.let { listOf(it.artist.name) + it.aliases }.orEmpty() }
            val known = names(targetId).map(::folded).toMutableSet()
            return sourceIds.flatMap(names).filter { known.add(folded(it)) }
        }
}

/** Names that only differ in this are the same alias. */
internal fun folded(name: String) = name.trim().lowercase()

class MergeViewModel(repository: DsotRepository) : DsotViewModel(repository) {
    private val _filter = MutableStateFlow("")
    private val _selected = MutableStateFlow(emptySet<String>())
    private val _review = MutableStateFlow<MergeReview?>(null)

    val groups: StateFlow<Load<List<DuplicateArtistGroup>>> =
        loaded { repository.read { duplicateArtistGroups() } }
    val artists: StateFlow<Load<List<ArtistSummary>>> =
        loaded { repository.read { listArtists() }.sortedBy(::sortKey) }
    val filter: StateFlow<String> = _filter.asStateFlow()
    val selected: StateFlow<Set<String>> = _selected.asStateFlow()

    /** `null` if nothing is about to be merged. */
    val review: StateFlow<MergeReview?> = _review.asStateFlow()

    fun setFilter(text: String) {
        _filter.value = text
    }

    fun toggle(id: String) = _selected.update { if (id in it) it - id else it + id }

    fun review(artists: List<ArtistSummary>) = act {
        val details = repository.read { artists.associate { it.id to getArtist(it.id) } }
        _review.value = MergeReview(artists, details)
    }

    fun include(id: String, isIncluded: Boolean) = _review.update { review ->
        review?.copy(included = if (isIncluded) review.included + id else review.included - id)
    }

    fun keep(id: String) = _review.update { it?.copy(targetId = id) }

    fun dismiss() {
        _review.value = null
    }

    fun merge(onMerged: (targetId: String, sourceIds: List<String>) -> Unit) = act {
        val review = _review.value?.takeIf { it.canMerge } ?: return@act
        _review.value = review.copy(problem = null)
        val result = attempt {
            repository.write { mergeArtists(review.targetId, review.sourceIds) }
        }
        when (result) {
            is Load.Ready -> {
                _review.value = null
                _selected.value = emptySet()
                val merged = plural(result.value.mergedCount, "artist")
                val aliases = plural(result.value.aliasesAdded, "alias", "aliases")
                say("Merged $merged into ${result.value.target.name}, $aliases added")
                onMerged(review.targetId, review.sourceIds)
            }
            // Next to the button, as the dialog covers messages.
            is Load.Failed -> _review.update { it?.copy(problem = result.message) }
            Load.Loading -> {}
        }
    }
}
