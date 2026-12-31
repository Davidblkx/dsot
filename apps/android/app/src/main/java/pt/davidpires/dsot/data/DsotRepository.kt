package pt.davidpires.dsot.data

import java.util.concurrent.locks.ReentrantReadWriteLock
import kotlin.concurrent.read
import kotlin.concurrent.write
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.withContext
import pt.davidpires.dsot.ffi.FfiPreparedTrack

/**
 * Runs everything on [io] threads. The library is opened by the first call, and again by the next
 * one if that failed.
 */
class DsotRepository(
    private val io: CoroutineDispatcher = Dispatchers.IO,
    private val open: () -> DsotBackend,
) {
    /** Held for reading by every call, and for writing to replace the backend. */
    private val lock = ReentrantReadWriteLock()
    private var backend: DsotBackend? = null

    private val _changes = MutableStateFlow(0)

    /** Counts changes, so that others know when to load again. */
    val changes: StateFlow<Int> = _changes.asStateFlow()

    suspend fun <T> read(action: DsotBackend.() -> T): T = withContext(io) {
        ensureOpen()
        lock.read { checkNotNull(backend) { "DSOT is closed" }.action() }
    }

    /** Like [read], for what changes something. Also announced on failure, as a part may be done. */
    suspend fun <T> write(action: DsotBackend.() -> T): T =
        try {
            read(action)
        } finally {
            _changes.update { it + 1 }
        }

    /** The best file of a recording that is available. Downloads it if needed. */
    suspend fun prepareRecordingPlayback(id: String): FfiPreparedTrack =
        read { prepareRecordingPlayback(id) }

    /** Like [prepareRecordingPlayback] for one file. */
    suspend fun preparePlayback(assetId: String): FfiPreparedTrack = read { preparePlayback(assetId) }

    /** Give up the download of a track. Does not wait. */
    fun cancelPlaybackPreparation() {
        lock.read { backend }?.cancelPlaybackPreparation()
    }

    /** Use the current settings. Waits for everything that is running. */
    suspend fun restart() {
        withContext(io) {
            // Ends downloads and a mirror run, which could take hours.
            lock.read { backend }?.run {
                cancelPlaybackPreparation()
                stopNetwork()
            }
            lock.write {
                backend?.close()
                backend = null
                backend = open()
            }
        }
        _changes.update { it + 1 }
    }

    private fun ensureOpen() {
        if (lock.read { backend } != null) return
        lock.write { if (backend == null) backend = open() }
    }
}
