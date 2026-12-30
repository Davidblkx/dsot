package pt.davidpires.dsot.ui.storage

import android.net.Uri
import java.io.File
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.withContext
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.data.FolderCopier
import pt.davidpires.dsot.data.deleteEmptyFolders
import pt.davidpires.dsot.ffi.CacheStats
import pt.davidpires.dsot.ffi.ImportReport
import pt.davidpires.dsot.ffi.ImportRequest
import pt.davidpires.dsot.ffi.OrganizeReport
import pt.davidpires.dsot.ffi.ScanReport
import pt.davidpires.dsot.ffi.StorageStatus
import pt.davidpires.dsot.ui.common.DsotViewModel
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.bytes
import pt.davidpires.dsot.ui.common.orNothing
import pt.davidpires.dsot.ui.common.plural

data class Storages(val all: List<StorageStatus>, val cache: CacheStats) {
    /** Volumes that can be imported into. */
    val managed: List<String>
        get() = all.filter { it.managed && it.kind == "local" }.map { it.name }
}

/** Renaming the files of a volume. */
data class Organizing(
    val volume: String,
    val writeTags: Boolean = false,
    /** What would happen with these options. Required before anything is done. */
    val preview: OrganizeReport? = null,
    val done: OrganizeReport? = null,
)

/** A folder that was picked and copied. */
data class Importing(
    val folder: File,
    val volume: String,
    val releaseRef: String = "",
    val writeTags: Boolean = false,
    val asIs: Boolean = false,
    /** Of the last preview or import. */
    val report: ImportReport? = null,
)

class StorageViewModel(
    repository: DsotRepository,
    private val copier: FolderCopier,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : DsotViewModel(repository) {
    private val _scanned = MutableStateFlow<ScanReport?>(null)
    private val _organizing = MutableStateFlow<Organizing?>(null)
    private val _importing = MutableStateFlow<Importing?>(null)

    /** Of the last scan. */
    val scanned: StateFlow<ScanReport?> = _scanned.asStateFlow()
    val organizing: StateFlow<Organizing?> = _organizing.asStateFlow()
    val importing: StateFlow<Importing?> = _importing.asStateFlow()

    val storages: StateFlow<Load<Storages>> = loaded {
        repository.read { Storages(storageStatus(), cacheStats()) }
    }

    /** All volumes without a name. */
    fun scan(volume: String? = null) = act {
        _scanned.value = null
        _scanned.value = repository.write { storageScan(listOfNotNull(volume)) }
    }

    fun prune() = act {
        val report = repository.write { cachePrune() }
        say("Deleted ${plural(report.evicted, "download")}, ${bytes(report.freedBytes)} are free")
    }

    fun startOrganizing(volume: String) {
        _organizing.value = Organizing(volume)
        previewOrganizing()
    }

    fun setWriteTags(writeTags: Boolean) {
        _organizing.update { it?.copy(writeTags = writeTags, preview = null, done = null) }
        previewOrganizing()
    }

    fun previewOrganizing() = act {
        val state = _organizing.value ?: return@act
        val report = repository.read { storageOrganize(state.volume, true, state.writeTags) }
        // Unless the options changed meanwhile.
        _organizing.update { if (it == state) it.copy(preview = report) else it }
    }

    /** Only what was shown before. */
    fun organize() = act {
        val state = _organizing.value?.takeIf { it.preview != null } ?: return@act
        val report = repository.write { storageOrganize(state.volume, false, state.writeTags) }
        _organizing.update { it?.copy(preview = null, done = report) }
    }

    fun stopOrganizing() {
        _organizing.value = null
    }

    /** Copy a picked folder, and ask how to import it. */
    fun pick(source: Uri, volume: String) = act {
        val folder = withContext(io) { copier.copy(source) }
        if (folder == null) say("There is no music in this folder.")
        else _importing.value = Importing(folder, volume)
    }

    fun editImport(change: (Importing) -> Importing) =
        _importing.update { state -> state?.let { change(it).copy(report = null) } }

    fun import(dryRun: Boolean) = act {
        val state = _importing.value ?: return@act
        val request = ImportRequest(
            path = state.folder.path,
            volume = state.volume,
            releaseRef = state.releaseRef.orNothing(),
            dryRun = dryRun,
            writeTags = state.writeTags,
            asIs = state.asIs,
            // They are copies. What is not imported stays for the inbox.
            moveFiles = true,
        )
        val report = repository.write { importDirectory(request) }
        _importing.update { it?.copy(report = report) }
    }

    /** Delete the copy, unless something of it was imported or waits in the inbox. */
    fun stopImporting() {
        val state = _importing.value ?: return
        _importing.value = null
        act {
            withContext(io) {
                if (state.report?.dryRun == false) deleteEmptyFolders(state.folder)
                else state.folder.deleteRecursively()
            }
        }
    }
}
