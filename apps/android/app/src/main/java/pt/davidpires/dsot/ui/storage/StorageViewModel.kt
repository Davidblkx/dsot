package pt.davidpires.dsot.ui.storage

import android.net.Uri
import androidx.lifecycle.viewModelScope
import java.io.File
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.transformLatest
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.data.FolderCopier
import pt.davidpires.dsot.data.deleteEmptyFolders
import pt.davidpires.dsot.ffi.CacheStats
import pt.davidpires.dsot.ffi.FfiMirrorReport
import pt.davidpires.dsot.ffi.FfiMirrorStatus
import pt.davidpires.dsot.ffi.ImportReport
import pt.davidpires.dsot.ffi.ImportRequest
import pt.davidpires.dsot.ffi.OrganizeReport
import pt.davidpires.dsot.ffi.ScanReport
import pt.davidpires.dsot.ffi.StorageStatus
import pt.davidpires.dsot.ui.common.DsotViewModel
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.attempt
import pt.davidpires.dsot.ui.common.bytes
import pt.davidpires.dsot.ui.common.orNothing
import pt.davidpires.dsot.ui.common.plural
import pt.davidpires.dsot.ui.common.valueOrNull

private const val ACTIVE_MS = 2_000L
private const val IDLE_MS = 15_000L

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

    private val _mirroring = MutableStateFlow(false)

    /** Whether the user started a mirror run that is not done yet. */
    val mirroring: StateFlow<Boolean> = _mirroring.asStateFlow()

    /** Looked up again and again while it is shown. */
    @OptIn(ExperimentalCoroutinesApi::class)
    val mirror: StateFlow<Load<FfiMirrorStatus>> =
        combine(_mirroring, repository.changes) { isStarted, _ -> isStarted }
            .transformLatest { isStarted ->
                while (true) {
                    val status = attempt { repository.read { mirrorStatus() } }
                    emit(status)
                    val isActive = isStarted || status.valueOrNull?.active == true
                    delay(if (isActive) ACTIVE_MS else IDLE_MS)
                }
            }
            .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), Load.Loading)

    /** Does not keep anything else from being done, as it can take hours. */
    fun mirrorNow() {
        if (!_mirroring.compareAndSet(expect = false, update = true)) return
        viewModelScope.launch {
            try {
                when (val report = attempt { repository.write { mirrorNow(null) } }) {
                    is Load.Ready -> say(describe(report.value))
                    is Load.Failed -> say(report.message)
                    Load.Loading -> Unit
                }
            } finally {
                _mirroring.value = false
            }
        }
    }

    private fun describe(report: FfiMirrorReport): String {
        val copied = "${plural(report.completed, "file")} copied"
        val missing = if (report.skipped > 0u) ", ${report.skipped} not available right now" else ""
        return if (report.stopped) "Mirroring stopped: $copied" else "$copied$missing"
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
