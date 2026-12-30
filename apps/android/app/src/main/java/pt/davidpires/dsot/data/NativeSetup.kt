package pt.davidpires.dsot.data

import android.content.Context

/** The part of `crates/ffi/src/android.rs` that needs to be called from Java. */
object NativeSetup {
    init {
        System.loadLibrary("dsot_ffi")
    }

    /** Once per process, with the application context and before anything uses the network. */
    @JvmStatic
    external fun install(context: Context)
}
