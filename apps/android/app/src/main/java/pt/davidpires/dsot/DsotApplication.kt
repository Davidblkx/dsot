package pt.davidpires.dsot

import android.app.Application
import android.content.Context
import android.os.Build
import android.provider.Settings
import android.util.Log
import androidx.media3.common.Player
import java.io.File
import pt.davidpires.dsot.data.AppFolders
import pt.davidpires.dsot.data.AppearanceStore
import pt.davidpires.dsot.data.ConfigView
import pt.davidpires.dsot.data.DocumentCopier
import pt.davidpires.dsot.data.DsotBackend
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.data.FolderCopier
import pt.davidpires.dsot.data.NativeSetup
import pt.davidpires.dsot.data.UniFfiDsotBackend
import pt.davidpires.dsot.data.flag
import pt.davidpires.dsot.data.reason
import pt.davidpires.dsot.data.text
import pt.davidpires.dsot.ffi.DsotApp
import pt.davidpires.dsot.ffi.FfiException
import pt.davidpires.dsot.ffi.initLogging
import pt.davidpires.dsot.ui.player.PlayerController

/** What the screens and the media service work with. */
class Services(
    val repository: DsotRepository,
    val appearance: AppearanceStore,
    val copier: FolderCopier,
    /** Folder of [FolderCopier]. DSOT may delete what is in it once it was imported. */
    val imports: File,
    val log: File,
    /** Connects to the media service. */
    val connectPlayer: suspend () -> Player,
)

class DsotApplication : Application() {
    val services: Services by lazy {
        val folders = AppFolders(this)
        Services(
            repository = DsotRepository { open(folders) },
            appearance = AppearanceStore(getSharedPreferences("appearance", MODE_PRIVATE)),
            copier = DocumentCopier(this, folders.imports),
            imports = folders.imports,
            log = folders.log,
            connectPlayer = { PlayerController.connect(this) },
        )
    }

    private val native by lazy { NativeSetup.install(this) }

    private fun open(folders: AppFolders): DsotBackend {
        native
        folders.prepare()
        val app = DsotApp.open(folders.data.path, folders.config.path, deviceName())
        val config = ConfigView.parse(app.getConfigJson()).config
        try {
            initLogging(config.text("log", "level"), config.text("log", "file").ifEmpty { null })
            if (config.flag("network", "enabled")) app.startNetwork()
        } catch (e: FfiException) {
            // The library works without both. Devices shows that it is offline.
            Log.w("dsot", e.reason)
        }
        return UniFfiDsotBackend(app)
    }

    private fun deviceName(): String =
        Settings.Global.getString(contentResolver, Settings.Global.DEVICE_NAME) ?: Build.MODEL
}

val Context.services: Services
    get() = (applicationContext as DsotApplication).services
