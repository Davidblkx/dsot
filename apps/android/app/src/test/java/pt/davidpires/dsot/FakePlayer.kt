package pt.davidpires.dsot

import android.os.Looper
import androidx.annotation.OptIn
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.SimpleBasePlayer
import androidx.media3.common.util.UnstableApi
import com.google.common.util.concurrent.Futures

/** Does what it is told without any sound. Tests say when a track is loaded. */
@OptIn(UnstableApi::class)
class FakePlayer : SimpleBasePlayer(Looper.getMainLooper()) {
    private var items = emptyList<MediaItem>()
    private var playbackState = STATE_IDLE
    private var wantsToPlay = false
    private var error: PlaybackException? = null
    private var position = 0L
    var isReleased = false

    /** Commands to go to another track or place. */
    val seeks = mutableListOf<Int>()

    fun become(state: Int, positionMs: Long = position) {
        playbackState = state
        position = positionMs
        invalidateState()
    }

    fun fail(reason: String) {
        error = PlaybackException(reason, null, PlaybackException.ERROR_CODE_IO_UNSPECIFIED)
        become(STATE_IDLE)
    }

    override fun getState(): State = State.Builder()
        .setAvailableCommands(Player.Commands.Builder().addAllCommands().build())
        .setPlaylist(
            items.map {
                MediaItemData.Builder(it.mediaId).setMediaItem(it).setIsSeekable(true)
                    .setDurationUs(200_000_000).build()
            },
        )
        .setPlaybackState(if (items.isEmpty()) STATE_IDLE else playbackState)
        .setPlayWhenReady(wantsToPlay, PLAY_WHEN_READY_CHANGE_REASON_USER_REQUEST)
        .setPlayerError(error)
        .setContentPositionMs { position }
        .build()

    private fun done(change: () -> Unit) = change().let { Futures.immediateVoidFuture() }

    override fun handleSetMediaItems(mediaItems: List<MediaItem>, startIndex: Int, startPositionMs: Long) =
        done {
            items = mediaItems
            position = 0
        }

    override fun handleRemoveMediaItems(fromIndex: Int, toIndex: Int) = done { items = emptyList() }

    override fun handlePrepare() = done {
        error = null
        playbackState = STATE_BUFFERING
    }

    override fun handleSetPlayWhenReady(playWhenReady: Boolean) = done { wantsToPlay = playWhenReady }

    override fun handleSeek(mediaItemIndex: Int, positionMs: Long, seekCommand: Int) =
        done {
            seeks += seekCommand
            position = maxOf(0, positionMs)
        }

    override fun handleStop() = done {
        playbackState = STATE_IDLE
        error = null
    }

    override fun handleRelease() = done { isReleased = true }
}
