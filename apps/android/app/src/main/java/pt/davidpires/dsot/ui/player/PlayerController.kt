package pt.davidpires.dsot.ui.player

import android.content.ComponentName
import android.content.Context
import androidx.annotation.OptIn
import androidx.compose.runtime.compositionLocalOf
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.common.util.Util
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.guava.await
import kotlinx.coroutines.launch
import pt.davidpires.dsot.auto.ASSET
import pt.davidpires.dsot.auto.DsotMediaLibraryService
import pt.davidpires.dsot.auto.RECORDING
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.attempt

private const val TICK_MS = 500L

enum class PlayerStatus { Idle, Fetching, Playing, Paused, Stopped, Error }

/** What is known about a track before it plays. */
data class TrackInfo(val title: String, val artist: String? = null, val album: String? = null)

data class PlayerUiState(
    val status: PlayerStatus = PlayerStatus.Idle,
    val track: TrackInfo? = null,
    val positionMs: Long = 0,
    val durationMs: Long? = null,
    val error: String? = null,
)

/** Plays tracks from a list or a search. `null` where nothing can be played, as in previews. */
val LocalPlayer = compositionLocalOf<PlayerController?> { null }

/** Tells the media service what to play. Music goes on when the screen is gone. */
@OptIn(UnstableApi::class)
class PlayerController(connect: suspend () -> Player) : ViewModel() {
    private val connection = viewModelScope.async(start = CoroutineStart.LAZY) {
        attempt(connect).also { if (it is Load.Ready) watch(it.value) }
    }
    private val _state = MutableStateFlow(PlayerUiState())
    private var player: Player? = null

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

    fun playAsset(assetId: String, info: TrackInfo) = play("$ASSET:$assetId", info)

    /** Play the best file of a recording that is available. */
    fun playRecording(recordingId: String, info: TrackInfo) = play("$RECORDING:$recordingId", info)

    fun togglePlayPause() = command { Util.handlePlayPauseButtonAction(it) }

    fun stop() = command {
        it.stop()
        it.clearMediaItems()
    }

    fun seekTo(positionMs: Long) = command {
        it.seekTo(positionMs)
        show(it)
    }

    private fun play(mediaId: String, info: TrackInfo) = command {
        val metadata = MediaMetadata.Builder()
            .setTitle(info.title)
            .setArtist(info.artist)
            .setAlbumTitle(info.album)
            .setMediaType(MediaMetadata.MEDIA_TYPE_MUSIC)
            .setIsBrowsable(false)
            .setIsPlayable(true)
            .build()
        it.setMediaItem(MediaItem.Builder().setMediaId(mediaId).setMediaMetadata(metadata).build())
        it.prepare()
        it.play()
    }

    private fun command(action: (Player) -> Unit) {
        viewModelScope.launch {
            when (val player = connection.await()) {
                is Load.Ready -> action(player.value)
                is Load.Failed ->
                    _state.value = PlayerUiState(PlayerStatus.Error, error = player.message)
                Load.Loading -> Unit
            }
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
    )
}
