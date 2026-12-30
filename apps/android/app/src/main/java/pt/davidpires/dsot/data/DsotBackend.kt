package pt.davidpires.dsot.data

import pt.davidpires.dsot.ffi.DsotApp
import pt.davidpires.dsot.ffi.DsotAppInterface
import pt.davidpires.dsot.ffi.FfiException

/** What DSOT can do. Tests replace it, as the real one needs a native library. All methods block. */
interface DsotBackend : DsotAppInterface {
    /** Version of the native library. */
    fun coreVersion(): String

    /** Let go of the library, so that it can be opened again. */
    fun close()
}

class UniFfiDsotBackend(private val app: DsotApp) : DsotBackend, DsotAppInterface by app {
    override fun coreVersion() = pt.davidpires.dsot.ffi.coreVersion()

    override fun close() {
        app.stopNetwork()
        app.destroy()
    }
}

/** Text for people that says what went wrong. */
val Throwable.reason: String
    get() = when (this) {
        is FfiException.InvalidInput -> reason
        is FfiException.NotFound -> reason
        is FfiException.Conflict -> reason
        is FfiException.LibraryNotEmpty -> reason
        is FfiException.Unprocessable -> reason
        is FfiException.Upstream -> reason
        is FfiException.Unavailable -> reason
        is FfiException.Internal -> reason
        else -> message ?: toString()
    }
