package pt.davidpires.dsot.ui.settings

import androidx.lifecycle.viewModelScope
import java.io.File
import java.io.RandomAccessFile
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import pt.davidpires.dsot.data.ConfigView
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.data.Update
import pt.davidpires.dsot.data.UpdateChecker
import pt.davidpires.dsot.data.text
import pt.davidpires.dsot.data.with
import pt.davidpires.dsot.ffi.DanglingFilesReport
import pt.davidpires.dsot.ui.common.DsotViewModel
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.attempt
import pt.davidpires.dsot.ui.common.bytes
import pt.davidpires.dsot.ui.common.plural

const val LOG_LINES = 200

data class SettingsState(
    /** As it is in use. */
    val saved: ConfigView,
    /** As it is on the screen. */
    val edited: JsonObject = saved.config,
) {
    val patch: JsonObject = ConfigPatchBuilder.build(saved.config, edited)
    val hasChanges: Boolean get() = patch.isNotEmpty()
}

class SettingsViewModel(
    repository: DsotRepository,
    val log: File,
    private val io: CoroutineDispatcher = Dispatchers.IO,
    private val updates: UpdateChecker = UpdateChecker(),
) : DsotViewModel(repository) {
    private val _state = MutableStateFlow<Load<SettingsState>>(Load.Loading)
    private val _logLines = MutableStateFlow<List<String>?>(null)
    private val _dangling = MutableStateFlow<DanglingFilesReport?>(null)

    val state: StateFlow<Load<SettingsState>> = _state.asStateFlow()

    /** The end of the log file while it is shown. */
    val logLines: StateFlow<List<String>?> = _logLines.asStateFlow()

    /** Files that were found and may be deleted. */
    val dangling: StateFlow<DanglingFilesReport?> = _dangling.asStateFlow()

    /** Of the native library. */
    val coreVersion: StateFlow<Load<String>> = loaded { repository.read { coreVersion() } }

    private val _update = MutableStateFlow<Load<Update?>?>(null)

    /** `null` until somebody asks. There is no update if the loaded value is `null`. */
    val update: StateFlow<Load<Update?>?> = _update.asStateFlow()

    init {
        load()
    }

    fun load() {
        act {
            _state.value = Load.Loading
            _state.value = attempt {
                SettingsState(ConfigView.parse(repository.read { getConfigJson() }))
            }
        }
    }

    /** Change a setting on the screen. `null` removes a volume. */
    fun set(value: JsonElement?, vararg path: String) = _state.update { load ->
        if (load !is Load.Ready) return@update load
        Load.Ready(load.value.copy(edited = load.value.edited.with(path.toList(), value)))
    }

    fun set(value: String, vararg path: String) = set(JsonPrimitive(value), *path)

    fun set(value: Boolean, vararg path: String) = set(JsonPrimitive(value), *path)

    fun set(value: List<String>, vararg path: String) =
        set(JsonArray(value.map(::JsonPrimitive)), *path)

    /** Of a local volume or bucket. Read-only ones are never mirrored to. */
    fun setMode(kind: String, name: String, mode: String) {
        set(mode, "storage", kind, name, "mode")
        if (mode == "read_only") set(false, "storage", kind, name, "auto_mirror")
    }

    fun setLogFile(isOn: Boolean) =
        set(if (isOn) JsonPrimitive(log.path) else JsonNull, "log", "file")

    fun discard() = _state.update { load ->
        if (load is Load.Ready) Load.Ready(SettingsState(load.value.saved)) else load
    }

    /** Write the changes to the library or to `config.toml`, and use them. */
    fun save() = act {
        val before = (_state.value as? Load.Ready)?.value?.takeIf { it.hasChanges } ?: return@act
        val answer = repository.write { patchConfigJson(before.patch.toString()) }
        val after = ConfigView.parse(answer)
        _state.value = Load.Ready(SettingsState(after))
        if (after.restartRequired) repository.restart()
        // The log is set up once, when the app starts.
        val hasNewLog = listOf("level", "file")
            .any { before.saved.config.text("log", it) != after.config.text("log", it) }
        say(if (hasNewLog) "Saved. Close and open DSOT to change the log." else "Saved")
    }

    /** Not one of the things done one at a time, as saving must not wait for the internet. */
    fun checkForUpdates(installed: String) {
        if (_update.value == Load.Loading) return
        _update.value = Load.Loading
        viewModelScope.launch {
            _update.value = attempt { withContext(io) { updates.check(installed) } }
        }
    }

    fun findDangling() = act {
        _dangling.value = null
        _dangling.value = repository.read { findDanglingFiles(null) }
    }

    /** Exactly the files that were shown. */
    fun deleteDangling() = act {
        val files = _dangling.value?.files ?: return@act
        val report = repository.write { deleteDanglingFiles(files) }
        _dangling.value = null
        val kept = if (report.skipped.isEmpty()) "" else " Kept ${report.skipped.joinToString()}"
        val deleted = plural(report.deletedCount, "file")
        say("Deleted $deleted, ${bytes(report.freedBytes)} freed.$kept")
    }

    fun showLog() = act { _logLines.value = withContext(io) { tail(log, LOG_LINES) } }

    fun hideLog() {
        _logLines.value = null
    }

    fun clearLog() = act {
        withContext(io) { if (log.exists()) log.writeText("") }
        _logLines.value = emptyList()
    }
}

/** The last lines, without reading a large file as a whole. */
internal fun tail(file: File, lines: Int): List<String> {
    if (!file.exists()) return emptyList()
    val bytes = RandomAccessFile(file, "r").use { source ->
        val size = minOf(source.length(), lines * MAX_LINE_BYTES)
        source.seek(source.length() - size)
        ByteArray(size.toInt()).also(source::readFully)
    }
    return bytes.decodeToString().lines().dropLastWhile(String::isEmpty).takeLast(lines)
}

private const val MAX_LINE_BYTES = 1024L
