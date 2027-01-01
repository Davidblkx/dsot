package pt.davidpires.dsot.auto

import android.app.PendingIntent
import android.content.Intent
import android.util.Log
import androidx.annotation.OptIn
import androidx.media3.common.MediaItem
import androidx.media3.common.util.UnstableApi
import androidx.media3.session.LibraryResult
import androidx.media3.session.MediaLibraryService
import androidx.media3.session.MediaLibraryService.LibraryParams
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSession.ControllerInfo
import androidx.media3.session.SessionError
import com.google.common.collect.ImmutableList
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.guava.future
import pt.davidpires.dsot.MainActivity
import pt.davidpires.dsot.data.reason
import pt.davidpires.dsot.ffi.FfiException
import pt.davidpires.dsot.services

/** Plays music for the app, and lets Android Auto browse, search and play the library. */
class DsotMediaLibraryService : MediaLibraryService() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    private var session: MediaLibrarySession? = null

    override fun onCreate() {
        super.onCreate()
        val files = CoroutineScope(scope.coroutineContext + Dispatchers.Default)
        val player = ExoPlayback(this, services.repository, files, scope).createPlayer(mainLooper)
        val callback = LibraryCallback(DsotMediaTree(services.repository), scope, packageName)
        session = MediaLibrarySession.Builder(this, player, callback)
            .setSessionActivity(openApp())
            .build()
    }

    /** What the notification opens. */
    private fun openApp() = PendingIntent.getActivity(
        this,
        0,
        Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
        PendingIntent.FLAG_IMMUTABLE,
    )

    override fun onGetSession(controllerInfo: ControllerInfo): MediaLibrarySession? = session

    override fun onDestroy() {
        scope.cancel()
        session?.run {
            player.release()
            release()
        }
        session = null
        super.onDestroy()
    }
}

@OptIn(UnstableApi::class)
internal class LibraryCallback(
    private val tree: DsotMediaTree,
    private val scope: CoroutineScope,
    private val ownPackage: String,
) : MediaLibraryService.MediaLibrarySession.Callback {

    /** The service is open to all apps, but the library is not. */
    override fun onConnect(
        session: MediaSession,
        controller: ControllerInfo,
    ): MediaSession.ConnectionResult {
        val isAllowed = controller.isTrusted ||
            controller.packageName == ownPackage ||
            session.isAutoCompanionController(controller) ||
            session.isAutomotiveController(controller) ||
            session.isMediaNotificationController(controller)
        return if (isAllowed) super.onConnect(session, controller)
        else MediaSession.ConnectionResult.reject()
    }

    override fun onGetLibraryRoot(
        session: MediaLibraryService.MediaLibrarySession,
        browser: ControllerInfo,
        params: LibraryParams?,
    ): ListenableFuture<LibraryResult<MediaItem>> =
        Futures.immediateFuture(LibraryResult.ofItem(tree.root, params))

    override fun onGetItem(
        session: MediaLibraryService.MediaLibrarySession,
        browser: ControllerInfo,
        mediaId: String,
    ): ListenableFuture<LibraryResult<MediaItem>> = scope.future {
        answer { tree.item(mediaId)?.let { LibraryResult.ofItem(it, null) } }
    }

    override fun onGetChildren(
        session: MediaLibraryService.MediaLibrarySession,
        browser: ControllerInfo,
        parentId: String,
        page: Int,
        pageSize: Int,
        params: LibraryParams?,
    ): ListenableFuture<LibraryResult<ImmutableList<MediaItem>>> = scope.future {
        answer { tree.children(parentId)?.let { list(it.page(page, pageSize), params) } }
    }

    override fun onSearch(
        session: MediaLibraryService.MediaLibrarySession,
        browser: ControllerInfo,
        query: String,
        params: LibraryParams?,
    ): ListenableFuture<LibraryResult<Void>> = scope.future {
        answer {
            val count = tree.search(query).size
            session.notifySearchResultChanged(browser, query, count, params)
            LibraryResult.ofVoid()
        }
    }

    override fun onGetSearchResult(
        session: MediaLibraryService.MediaLibrarySession,
        browser: ControllerInfo,
        query: String,
        page: Int,
        pageSize: Int,
        params: LibraryParams?,
    ): ListenableFuture<LibraryResult<ImmutableList<MediaItem>>> = scope.future {
        answer { list(tree.search(query).page(page, pageSize), params) }
    }

    /** Controllers only send ids back. Cars and others start a queue with what was chosen. */
    override fun onAddMediaItems(
        mediaSession: MediaSession,
        controller: ControllerInfo,
        mediaItems: List<MediaItem>,
    ): ListenableFuture<List<MediaItem>> = scope.future {
        listOfNotNull(mediaItems.firstNotNullOfOrNull { tree.play(it.mediaId) })
    }

    private fun list(items: List<MediaItem>, params: LibraryParams?) =
        LibraryResult.ofItemList(items, params)

    /** `null` stands for an id that does not exist. */
    private suspend fun <T : Any> answer(
        action: suspend () -> LibraryResult<T>?,
    ): LibraryResult<T> =
        try {
            action() ?: LibraryResult.ofError(SessionError.ERROR_BAD_VALUE)
        } catch (e: FfiException) {
            Log.w("dsot", e.reason)
            val isMissing = e is FfiException.NotFound || e is FfiException.InvalidInput
            LibraryResult.ofError(
                if (isMissing) SessionError.ERROR_BAD_VALUE else SessionError.ERROR_UNKNOWN,
            )
        }
}
