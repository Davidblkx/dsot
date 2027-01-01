package pt.davidpires.dsot.auto

import android.content.Context
import android.net.Uri
import android.os.Looper
import android.os.PowerManager
import androidx.annotation.OptIn
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.ForwardingSimpleBasePlayer
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.datasource.ResolvingDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.exoplayer.upstream.DefaultLoadErrorHandlingPolicy
import androidx.media3.exoplayer.upstream.LoadErrorHandlingPolicy.LoadErrorInfo
import java.io.File
import java.io.IOException
import java.io.InterruptedIOException
import java.util.concurrent.ExecutionException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.guava.future
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.data.reason

private const val SCHEME = "dsot"
const val ASSET = "asset"
const val RECORDING = "recording"

/** More than enough to ask the library for the next track. */
private const val NEXT_TRACK_MS = 5_000L

/** This item, played from an [ASSET] or the best file of a [RECORDING]. */
fun MediaItem.from(kind: String, id: String): MediaItem = buildUpon()
    .setUri(Uri.Builder().scheme(SCHEME).authority(kind).appendPath(id).build())
    .build()

/** Plays files of the library, which are downloaded first if they are not on this device. */
@OptIn(UnstableApi::class)
class ExoPlayback(
    private val context: Context,
    private val repository: DsotRepository,
    /** Finds files. */
    private val scope: CoroutineScope,
    /** On the thread of the player. */
    private val main: CoroutineScope,
) : PlaybackDelegate {
    override fun createPlayer(looper: Looper): Player {
        val files = ResolvingDataSource.Factory(
            DefaultDataSource.Factory(context),
            TrackResolver(repository, scope),
        )
        val sources = DefaultMediaSourceFactory(files).setLoadErrorHandlingPolicy(NoRetries)
        val music = AudioAttributes.Builder()
            .setUsage(C.USAGE_MEDIA)
            .setContentType(C.AUDIO_CONTENT_TYPE_MUSIC)
            .build()
        val player = ExoPlayer.Builder(context, sources)
            .setLooper(looper)
            .setAudioAttributes(music, true)
            .setHandleAudioBecomingNoisy(true)
            // Tracks may have to come from another device first.
            .setWakeMode(C.WAKE_MODE_NETWORK)
            .build()
        return QueuePlayer(ExplainingPlayer(player), repository, main, ::stayAwake)
    }

    /** The player holds its own lock only while it has something to play. */
    private fun stayAwake() {
        context.getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "dsot:next-track")
            .acquire(NEXT_TRACK_MS)
    }
}

/** Why there is no file to play, in words for people. */
class TrackUnavailable(reason: String) : IOException(reason)

/**
 * Finds the files of [from]. The player asks on its own thread for loading, so that it is
 * buffering in the meantime, and interrupts it when another track is wanted.
 */
@OptIn(UnstableApi::class)
internal class TrackResolver(
    private val repository: DsotRepository,
    private val scope: CoroutineScope,
) : ResolvingDataSource.Resolver {
    /** Seeking opens the file again. */
    private var last: Pair<Uri, File>? = null
    private var wish = 0

    override fun resolveDataSpec(dataSpec: DataSpec): DataSpec {
        val uri = dataSpec.uri
        if (uri.scheme != SCHEME) return dataSpec
        val known = synchronized(this) { last }?.takeIf { it.first == uri && it.second.exists() }
        val file = known?.second ?: prepare(uri).also { synchronized(this) { last = uri to it } }
        return dataSpec.withUri(Uri.fromFile(file))
    }

    private fun prepare(uri: Uri): File {
        val own = synchronized(this) { ++wish }
        val id = uri.lastPathSegment.orEmpty()
        val track = scope.future {
            if (uri.authority == ASSET) repository.preparePlayback(id)
            else repository.prepareRecordingPlayback(id)
        }
        try {
            return File(track.get().path)
        } catch (e: ExecutionException) {
            throw TrackUnavailable((e.cause ?: e).reason)
        } catch (_: InterruptedException) {
            // The next track gives up this one by itself.
            synchronized(this) { if (own == wish) repository.cancelPlaybackPreparation() }
            throw InterruptedIOException()
        }
    }
}

/** DSOT itself tried everything already. */
@OptIn(UnstableApi::class)
private object NoRetries : DefaultLoadErrorHandlingPolicy() {
    override fun getRetryDelayMsFor(loadErrorInfo: LoadErrorInfo): Long =
        if (loadErrorInfo.exception is TrackUnavailable) C.TIME_UNSET
        else super.getRetryDelayMsFor(loadErrorInfo)
}

/** Tells phones and cars why something cannot be played, instead of "Source error". */
@OptIn(UnstableApi::class)
private class ExplainingPlayer(player: Player) : ForwardingSimpleBasePlayer(player) {
    override fun getState(): State {
        val state = super.getState()
        val error = state.playerError ?: return state
        return state.buildUpon().setPlayerError(explained(error)).build()
    }

    /** The same one for the same error, as others are told about every new one. */
    private fun explained(error: PlaybackException): PlaybackException {
        val (known, text) = last ?: (null to null)
        if (known === error && text != null) return text
        val reason = generateSequence<Throwable>(error) { it.cause }
            .firstNotNullOfOrNull { it as? TrackUnavailable }?.message
            ?: "This file cannot be played. Android may not know its format."
        return PlaybackException(reason, error, error.errorCode).also { last = error to it }
    }

    private var last: Pair<PlaybackException, PlaybackException>? = null
}
