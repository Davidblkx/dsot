package pt.davidpires.dsot.data

import android.content.Context
import android.os.Environment
import java.io.File

/** Where DSOT keeps things on this device. */
class AppFolders(context: Context) {
    /** Private to the app. */
    val data: File = context.filesDir
    val config: File = data.resolve("config.toml")
    val log: File = data.resolve("logs/dsot.log")

    /** Can be reached over USB. Not available without shared storage, so there is a fallback. */
    private val shared: File = context.getExternalFilesDir(null) ?: data
    val music: File =
        context.getExternalFilesDir(Environment.DIRECTORY_MUSIC) ?: data.resolve("Music")

    /** Copies of folders to import. Albums that wait in the inbox stay here. */
    val imports: File = shared.resolve("Import")

    /** The first start decides where music goes. It can be changed in the settings. */
    fun prepare() {
        music.mkdirs()
        if (config.exists()) return
        config.writeText(initialConfig(music.path))
    }
}

/** JSON strings are valid in TOML as well. */
internal fun initialConfig(musicPath: String): String = """
    # Settings of DSOT. They can be changed in the app, which keeps comments.
    [storage.local.default]
    path = ${kotlinx.serialization.json.JsonPrimitive(musicPath)}
    mode = "managed"

""".trimIndent()
