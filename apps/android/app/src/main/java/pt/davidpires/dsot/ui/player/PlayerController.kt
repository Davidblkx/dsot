package pt.davidpires.dsot.ui.player

import android.content.ComponentName
import android.content.Context
import androidx.annotation.OptIn
import androidx.compose.runtime.compositionLocalOf
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.media3.common.C
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.common.util.Util
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.guava.await
import kotlinx.coroutines.launch
import pt.davidpires.dsot.auto.DsotMediaLibraryService
import pt.davidpires.dsot.auto.QueuePosition
import pt.davidpires.dsot.auto.activeItem
import pt.davidpires.dsot.auto.queuePosition
import pt.davidpires.dsot.auto.toMediaItem
import pt.davidpires.dsot.data.DsotBackend
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.ffi.ListItem
import pt.davidpires.dsot.ffi.QueueDetails
import pt.davidpires.dsot.ffi.StartQueueRequest
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.attempt
import pt.davidpires.dsot.ui.common.valueOrNull

private const val TICK_MS = 500L

enum class PlayerStatus { Idle, Fetching, Playing, Paused, Stopped, Error }

/** What is shown about a track. */
data class TrackInfo(val title: String, val artist: String? = null, val album: String? = null)

data class PlayerUiState(
    val status: PlayerStatus = PlayerStatus.Idle,
    val track: TrackInfo? = null,
    val positionMs: Long = 0,
    val durationMs: Long? = null,
    val error: String? = null,
    /** Where it is in a queue. */
    val position: QueuePosition? = null,
)

/** Plays what lists and searches show. `null` where nothing can be played, as in previews. */
val LocalPlayer = compositionLocalOf<PlayerController?> { null }

/** Tells the media service what to play. Music goes on when the screen is gone. */
@OptIn(UnstableApi::class)
class PlayerController(
    private val repository: DsotRepository,
    connect: suspend () -> Player,
) : ViewModel() {
    private val connection = viewModelScope.async(start = CoroutineStart.LAZY) {
        attempt(connect).also { if (it is Load.Ready) watch(it.value) }
    }
    private val _state = MutableStateFlow(PlayerUiState())
    private var player: Player? = null
    private var opening: Job? = null

    val state: StateFlow<PlayerUiState> = _state.asStateFlow()

    init {
        // Something could be playing already.
        viewModelScope.launch { connection.await() }
        viewModelScope.launch {
            while (true) {
                delay(TICK_MS)
                player?.takeIf { it.isPlaying }?.let(::show)
            }
        }
    }

    /** Start a queue and play it. */
    fun start(request: StartQueueRequest, title: String) = open(title) { startQueue(request) }

    /** Go on with a queue, also with one of another device. */
    fun resume(queueId: String, title: String) = open(title) { resumeQueue(queueId) }

    /** Play another item of a queue, and then the ones after it. */
    fun playItem(queueId: String, item: ListItem) =
        open(item.title) { setActiveQueueItem(queueId, item.id) }

    fun next() = command { it.seekToNext() }

    fun previous() = command { it.seekToPrevious() }

    fun togglePlayPause() = command { Util.handlePlayPauseButtonAction(it) }

    fun stop() = command {
        it.stop()
        it.clearMediaItems()
        show(it)
    }

    fun seekTo(positionMs: Long) = command {
        it.seekTo(positionMs)
        show(it)
    }

    /** Play the active item of a queue. Problems are shown where the track would be. */
    private fun open(title: String, request: DsotBackend.() -> QueueDetails) {
        // Only the last thing that was chosen counts.
        opening?.cancel()
        opening = command { player -> open(player, title, request) }
    }

    private suspend fun open(player: Player, title: String, request: DsotBackend.() -> QueueDetails) {
        val loaded = attempt { repository.write(request) }
        val item = loaded.valueOrNull?.let { it.activeItem?.toMediaItem(it.queue.id) }
        if (item == null) {
            val problem = (loaded as? Load.Failed)?.message ?: "There is nothing in this queue."
            _state.value = PlayerUiState(PlayerStatus.Error, TrackInfo(title), error = problem)
            return
        }
        player.setMediaItem(item)
        player.prepare()
        player.play()
    }

    private fun command(action: suspend (Player) -> Unit): Job =
        viewModelScope.launch {
            when (val player = connection.await()) {
                is Load.Ready -> action(player.value)
                is Load.Failed ->
                    _state.value = PlayerUiState(PlayerStatus.Error, error = player.message)
                Load.Loading -> Unit
            }
        }

    private fun watch(player: Player) {
        this.player = player
        player.addListener(object : Player.Listener {
            override fun onEvents(player: Player, events: Player.Events) = show(player)
        })
        show(player)
    }

    private fun show(player: Player) {
        _state.value = player.uiState()
    }

    override fun onCleared() {
        player?.release()
    }

    companion object {
        /** Starts the service, which stays for as long as it plays. */
        suspend fun connect(context: Context): Player {
            val service = ComponentName(context, DsotMediaLibraryService::class.java)
            return MediaController.Builder(context, SessionToken(context, service)).buildAsync().await()
        }
    }
}

private fun Player.uiState(): PlayerUiState {
    if (currentMediaItem == null) return PlayerUiState()
    val problem = playerError
    val status = when {
        problem != null -> PlayerStatus.Error
        playbackState == Player.STATE_BUFFERING -> PlayerStatus.Fetching
        playbackState == Player.STATE_READY ->
            if (isPlaying) PlayerStatus.Playing else PlayerStatus.Paused
        else -> PlayerStatus.Stopped
    }
    val metadata = mediaMetadata
    return PlayerUiState(
        status,
        TrackInfo(
            metadata.title?.toString().orEmpty(),
            metadata.artist?.toString(),
            metadata.albumTitle?.toString(),
        ),
        if (status == PlayerStatus.Stopped) 0 else currentPosition,
        duration.takeIf { it != C.TIME_UNSET } ?: metadata.durationMs,
        problem?.message,
        currentMediaItem?.queuePosition,
    )
}
