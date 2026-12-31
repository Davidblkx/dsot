package pt.davidpires.dsot.auto

import android.os.Looper
import androidx.media3.common.Player

/** Makes the player of the media service. */
fun interface PlaybackDelegate {
    fun createPlayer(looper: Looper): Player
}
