package pt.davidpires.dsot.auto

import android.util.Log
import androidx.annotation.OptIn
import androidx.media3.common.ForwardingSimpleBasePlayer
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import com.google.common.util.concurrent.ListenableFuture
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.guava.future
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.data.reason
import pt.davidpires.dsot.ffi.FfiException

/** Give up after so many tracks in a row that cannot be played. */
private const val MAX_FAILURES = 5

/**
 * Goes through a queue of the library. [player] only ever has one item, and the library is asked
 * for the next one when it is needed, as every device can change the queue until then.
 *
 * Everything happens on the thread of [scope], which has to be the one of the player.
 */
@OptIn(UnstableApi::class)
internal class QueuePlayer(
    player: Player,
    private val repository: DsotRepository,
    private val scope: CoroutineScope,
    /** Keeps the device awake for a moment, as nothing plays until the next track is known. */
    private val stayAwake: () -> Unit = {},
) : ForwardingSimpleBasePlayer(player) {
    /** Changes whenever something else is played. */
    private var wish = 0
    private var failures = 0

    /** Nobody asked for this track, so another one can be tried. */
    private var follows = false

    /** Steps are made one after the other, as each depends on the last. */
    private val steps = Mutex()

    init {
        player.addListener(object : Player.Listener {
            override fun onPlaybackStateChanged(playbackState: Int) {
                if (playbackState == Player.STATE_ENDED) goOn(ended = true)
            }

            override fun onIsPlayingChanged(isPlaying: Boolean) {
                if (isPlaying) failures = 0
            }

            override fun onPlayerError(error: PlaybackException) {
                if (follows && ++failures < MAX_FAILURES) goOn(ended = false)
            }
        })
    }

    /** There is always something before and after a track of a queue, or so it seems. */
    override fun getState(): State {
        val state = super.getState()
        if (player.currentMediaItem?.queuePosition == null) return state
        val commands = state.availableCommands.buildUpon()
            .addAll(Player.COMMAND_SEEK_TO_NEXT, Player.COMMAND_SEEK_TO_PREVIOUS)
            .build()
        return state.buildUpon().setAvailableCommands(commands).build()
    }

    override fun handleSetMediaItems(
        mediaItems: List<MediaItem>,
        startIndex: Int,
        startPositionMs: Long,
    ): ListenableFuture<*> {
        userWants()
        return super.handleSetMediaItems(mediaItems, startIndex, startPositionMs)
    }

    override fun handleStop(): ListenableFuture<*> {
        userWants()
        return super.handleStop()
    }

    override fun handleSeek(
        mediaItemIndex: Int,
        positionMs: Long,
        seekCommand: Int,
    ): ListenableFuture<*> {
        val forward = when (seekCommand) {
            Player.COMMAND_SEEK_TO_NEXT, Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM -> true
            Player.COMMAND_SEEK_TO_PREVIOUS, Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM -> false
            else -> null
        }
        if (forward == null || player.currentMediaItem?.queuePosition == null) {
            return super.handleSeek(mediaItemIndex, positionMs, seekCommand)
        }
        failures = 0
        return scope.future { step(forward) }
    }

    private fun userWants() {
        wish += 1
        failures = 0
        follows = false
    }

    private fun goOn(ended: Boolean) {
        if (player.currentMediaItem?.queuePosition == null) return
        stayAwake()
        val wish = wish
        // Unless something else was asked for in the meantime.
        scope.launch { step(forward = true, ended, isWanted = { wish == this@QueuePlayer.wish }) }
    }

    /** Without another item, a track that ended just stays, and Next closes the player. */
    private suspend fun step(
        forward: Boolean,
        ended: Boolean = false,
        isWanted: (() -> Boolean)? = null,
    ) = steps.withLock {
        val (queueId, from) = player.currentMediaItem?.queuePosition ?: return@withLock
        if (isWanted?.invoke() == false) return@withLock
        val before = wish
        val item = try {
            repository.write {
                if (forward) nextQueueItem(queueId, from, ended) else previousQueueItem(queueId, from)
            }
        } catch (e: FfiException) {
            // Another device may have deleted the queue.
            Log.w("dsot", e.reason)
            return@withLock
        }
        if (before != wish) return@withLock
        if (item != null) {
            wish += 1
            follows = isWanted != null
            player.setMediaItem(item.toMediaItem(queueId))
            player.prepare()
            player.play()
        } else if (isWanted == null) {
            player.stop()
            player.clearMediaItems()
        }
    }
}
