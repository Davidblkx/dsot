package pt.davidpires.dsot.auto

import android.os.Looper
import androidx.annotation.OptIn
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.SimpleBasePlayer
import androidx.media3.common.util.UnstableApi
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture

/** Makes the player of the media service. */
fun interface PlaybackDelegate {
    fun createPlayer(looper: Looper): Player
}

/** DSOT cannot play music yet. */
object NoPlayback : PlaybackDelegate {
    override fun createPlayer(looper: Looper): Player = SilentPlayer(looper)
}

/** Takes a list of tracks and tells that they cannot be played, so that cars do not wait. */
@OptIn(UnstableApi::class)
private class SilentPlayer(looper: Looper) : SimpleBasePlayer(looper) {
    private var items = emptyList<MediaItem>()
    private var index = 0

    override fun getState(): State = State.Builder()
        .setAvailableCommands(COMMANDS)
        .setPlaylist(
            items.mapIndexed { index, item ->
                MediaItemData.Builder(index).setMediaItem(item).build()
            },
        )
        .setCurrentMediaItemIndex(index)
        .setPlaybackState(STATE_IDLE)
        .setPlayerError(if (items.isEmpty()) null else UNSUPPORTED)
        .build()

    override fun handleSetMediaItems(
        mediaItems: List<MediaItem>,
        startIndex: Int,
        startPositionMs: Long,
    ): ListenableFuture<*> {
        items = mediaItems
        index = startIndex.coerceIn(0, maxOf(0, mediaItems.lastIndex))
        return Futures.immediateVoidFuture()
    }

    override fun handlePrepare(): ListenableFuture<*> = Futures.immediateVoidFuture()

    override fun handleSetPlayWhenReady(playWhenReady: Boolean): ListenableFuture<*> =
        Futures.immediateVoidFuture()

    override fun handleStop(): ListenableFuture<*> = Futures.immediateVoidFuture()

    override fun handleRelease(): ListenableFuture<*> = Futures.immediateVoidFuture()

    private companion object {
        val UNSUPPORTED = PlaybackException(
            "DSOT cannot play music yet",
            null,
            PlaybackException.ERROR_CODE_NOT_SUPPORTED,
        )
        val COMMANDS: Player.Commands = Player.Commands.Builder()
            .addAll(
                Player.COMMAND_SET_MEDIA_ITEM,
                Player.COMMAND_CHANGE_MEDIA_ITEMS,
                Player.COMMAND_PREPARE,
                Player.COMMAND_PLAY_PAUSE,
                Player.COMMAND_STOP,
                Player.COMMAND_RELEASE,
                Player.COMMAND_GET_CURRENT_MEDIA_ITEM,
                Player.COMMAND_GET_TIMELINE,
                Player.COMMAND_GET_METADATA,
            )
            .build()
    }
}
