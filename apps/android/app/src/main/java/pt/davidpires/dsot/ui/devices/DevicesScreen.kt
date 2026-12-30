package pt.davidpires.dsot.ui.devices

import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.os.PersistableBundle
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import pt.davidpires.dsot.Services
import pt.davidpires.dsot.ffi.DeviceInfo
import pt.davidpires.dsot.ffi.PairedDevice
import pt.davidpires.dsot.ui.common.Badge
import pt.davidpires.dsot.ui.common.ConfirmButton
import pt.davidpires.dsot.ui.common.Field
import pt.davidpires.dsot.ui.common.Heading
import pt.davidpires.dsot.ui.common.Loaded
import pt.davidpires.dsot.ui.common.Mono
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Page
import pt.davidpires.dsot.ui.common.Screen
import pt.davidpires.dsot.ui.common.Section
import pt.davidpires.dsot.ui.common.Wrapping
import pt.davidpires.dsot.ui.common.moment
import pt.davidpires.dsot.ui.theme.LocalPalette

@Composable
fun DevicesScreen(services: Services) {
    val model = viewModel { DevicesViewModel(services.repository) }
    val devices by model.devices.collectAsStateWithLifecycle()
    val busy by model.busy.collectAsStateWithLifecycle()
    Screen("Devices", model.messages) {
        Loaded(devices, model::retry) { (own, paired) ->
            Page {
                OwnDevice(own, busy) { model.setOnline(it) }
                if (own.online) {
                    Invite(model, busy)
                    Pair(busy) { ticket, onPaired -> model.pair(ticket, onPaired) }
                }
                PairedDevices(model, paired, own.online, busy)
            }
        }
    }
}

@Composable
private fun OwnDevice(own: DeviceInfo, busy: Boolean, onOnline: (Boolean) -> Unit) {
    val palette = LocalPalette.current
    Section(own.name) {
        Wrapping {
            Badge("this device")
            if (own.online) Badge("online", palette.success) else Badge("offline", palette.warning)
        }
        Mono(own.endpointId)
        Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
            Text("Connect to other devices")
            Switch(
                own.online,
                onOnline,
                Modifier.semantics { contentDescription = "Connect to other devices" },
                enabled = !busy,
            )
        }
        if (!own.online) Muted("Needed to pair and sync. Settings → Network decides how DSOT starts.")
    }
}

@Composable
private fun Invite(model: DevicesViewModel, busy: Boolean) {
    val ticket by model.ticket.collectAsStateWithLifecycle()
    val context = LocalContext.current
    Section("Invite another device") {
        Muted("Make a ticket here and enter it on the other device. It works once.")
        ticket?.let { text ->
            SelectionContainer { Mono(text) }
            Wrapping {
                Button({ context.copyTicket(text) }) { Text("Copy") }
                OutlinedButton({ context.shareTicket(text) }) { Text("Share") }
            }
        }
        OutlinedButton({ model.createTicket() }, enabled = !busy) {
            Text(if (ticket == null) "Create pairing ticket" else "New ticket")
        }
    }
}

/** Marked as sensitive, so that the system does not show it. */
private fun Context.copyTicket(ticket: String) {
    val clip = ClipData.newPlainText("DSOT pairing ticket", ticket)
    clip.description.extras = PersistableBundle().apply {
        // The constant for it is only there since Android 13.
        val key = if (android.os.Build.VERSION.SDK_INT >= 33) ClipDescription.EXTRA_IS_SENSITIVE
        else "android.content.extra.IS_SENSITIVE"
        putBoolean(key, true)
    }
    getSystemService(ClipboardManager::class.java).setPrimaryClip(clip)
}

private fun Context.shareTicket(ticket: String) {
    val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, ticket)
    startActivity(Intent.createChooser(send, "Share pairing ticket"))
}

@Composable
private fun Pair(busy: Boolean, onPair: (ticket: String, onPaired: () -> Unit) -> Unit) {
    var ticket by rememberSaveable { mutableStateOf("") }
    Section("Pair with a ticket") {
        Field("Ticket of the other device", ticket, { ticket = it }, lines = 3)
        Button({ onPair(ticket) { ticket = "" } }, enabled = !busy && ticket.isNotBlank()) {
            Text("Pair")
        }
    }
}

@Composable
private fun PairedDevices(
    model: DevicesViewModel,
    paired: List<PairedDevice>,
    isOnline: Boolean,
    busy: Boolean,
) {
    val outcomes by model.outcomes.collectAsStateWithLifecycle()
    val palette = LocalPalette.current
    Heading("Paired devices")
    if (paired.isEmpty()) return Muted("No other devices yet.")
    if (isOnline) {
        Button({ model.sync() }, enabled = !busy) { Text(if (busy) "Working…" else "Sync now") }
    }
    for (outcome in outcomes) {
        val color = if (outcome.error == null) palette.success else MaterialTheme.colorScheme.error
        Text(describe(outcome), color = color)
    }
    for (device in paired) {
        Section(device.name) {
            Muted("Seen ${moment(device.lastSeenMs)}")
            Mono(device.endpointId)
            Wrapping {
                if (isOnline) {
                    TextButton({ model.sync(device.endpointId) }, enabled = !busy) { Text("Sync") }
                }
                ConfirmButton(
                    label = "Unpair",
                    title = "Unpair ${device.name}?",
                    text = "It keeps its library, but does not sync with your devices anymore.",
                    onConfirm = { model.unpair(device.endpointId) },
                    enabled = !busy,
                )
            }
        }
    }
}
