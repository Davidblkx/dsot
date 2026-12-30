package pt.davidpires.dsot.ui.storage

import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import pt.davidpires.dsot.ffi.FfiMirrorStatus
import pt.davidpires.dsot.ui.common.Badge
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Section
import pt.davidpires.dsot.ui.common.Wrapping
import pt.davidpires.dsot.ui.common.bytes
import pt.davidpires.dsot.ui.common.moment
import pt.davidpires.dsot.ui.common.plural
import pt.davidpires.dsot.ui.common.valueOrNull
import pt.davidpires.dsot.ui.theme.LocalPalette

@Composable
fun MirrorSection(model: StorageViewModel) {
    val status by model.mirror.collectAsStateWithLifecycle()
    val isStarted by model.mirroring.collectAsStateWithLifecycle()
    val shown = status.valueOrNull ?: return
    Section("Mirroring") {
        if (shown.enabledVolumes.isEmpty()) {
            Muted("No storage gets a copy of every file. Choose one in Settings.")
        } else {
            Mirroring(shown, isStarted || shown.active) { model.mirrorNow() }
        }
        if (shown.failedPeers.isNotEmpty()) {
            Muted("Not reachable: ${shown.failedPeers.joinToString()}")
        }
        Problems(shown.errors)
    }
}

@Composable
private fun Mirroring(status: FfiMirrorStatus, isActive: Boolean, onStart: () -> Unit) {
    Wrapping {
        if (status.active) Badge("active", LocalPalette.current.info) else Badge("idle")
    }
    Text(summary(status))
    Muted("Last checked: ${moment(status.lastRunMs)}. DSOT mirrors only while the app is open.")
    OutlinedButton(onStart, enabled = !isActive) {
        Text(if (isActive) "Mirroring…" else "Mirror now")
    }
}

internal fun summary(status: FfiMirrorStatus): String {
    val target = status.currentVolume ?: status.enabledVolumes.joinToString()
    val copied = "${plural(status.completed, "file")} copied (${bytes(status.bytesTransferred)})"
    return "To $target: $copied, ${status.pending} pending"
}
