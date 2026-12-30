package pt.davidpires.dsot.ui.inbox

import java.io.File
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.data.deleteEmptyFolders
import pt.davidpires.dsot.ffi.ImportRequest
import pt.davidpires.dsot.ffi.InboxItem
import pt.davidpires.dsot.ffi.InboxStatus
import pt.davidpires.dsot.ffi.SearchResults
import pt.davidpires.dsot.ui.common.DsotViewModel
import pt.davidpires.dsot.ui.common.Load

/** Something of the library that an entry can become. */
data class Target(val id: String, val label: String)

class InboxViewModel(
    repository: DsotRepository,
    /** Copies of imported folders, whose files are moved. Others are left alone. */
    private val imports: File,
) : DsotViewModel(repository) {
    private val _status = MutableStateFlow(InboxStatus.PENDING)
    private val _targets = MutableStateFlow<List<Target>?>(null)

    val status: StateFlow<InboxStatus> = _status.asStateFlow()

    /** Found by [findTargets]; `null` before a search. */
    val targets: StateFlow<List<Target>?> = _targets.asStateFlow()

    val items: StateFlow<Load<List<InboxItem>>> = loaded(_status) { status ->
        repository.read { listInbox(status) }
    }

    fun filter(status: InboxStatus) {
        _status.value = status
    }

    fun capture(kind: String, content: String) = act {
        repository.write { createInbox(kind, content.trim()) }
        _status.value = InboxStatus.PENDING
    }

    fun findTargets(query: String) = act {
        _targets.value = null
        _targets.value = repository.read { search(query.trim()) }.toTargets()
    }

    fun forgetTargets() {
        _targets.value = null
    }

    fun resolve(id: String, target: Target) = act {
        repository.write { resolveInbox(id, target.id) }
        say("Resolved")
    }

    /** With the files if they are here, or only the release. */
    fun importSuggestion(item: InboxItem, releaseRef: String) = act {
        val album = item.album
        if (album == null || !album.isHere) {
            repository.write { resolveInbox(item.id, catalogImport(releaseRef).release.id) }
            return@act say("Imported the release and resolved the entry")
        }
        val source = File(album.sourceDir)
        val isCopy = source.canonicalFile.startsWith(imports.canonicalFile)
        val request = ImportRequest(
            path = album.sourceDir,
            releaseRef = releaseRef,
            moveFiles = isCopy,
        )
        // Importing the files resolves the entry itself.
        val report = repository.write { importDirectory(request) }
        if (isCopy) deleteEmptyFolders(source)
        val problem = report.errors.firstOrNull()
        say(problem?.let { "${it.item}: ${it.reason}" } ?: "Imported ${album.title}")
    }

    fun fail(id: String) = act { repository.write { failInbox(id) } }

    fun reopen(id: String) = act { repository.write { reopenInbox(id) } }

    fun delete(id: String) = act { repository.write { deleteInbox(id) } }
}

private fun SearchResults.toTargets(): List<Target> =
    releases.map { Target(it.id, "Release: ${it.title}") } +
        artists.map { Target(it.id, "Artist: ${it.name}") } +
        releaseGroups.map { Target(it.id, "Group: ${it.title}") } +
        recordings.map { Target(it.id, "Recording: ${it.title}") }
