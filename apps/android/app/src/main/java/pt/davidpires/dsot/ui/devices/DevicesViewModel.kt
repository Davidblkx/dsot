package pt.davidpires.dsot.ui.devices

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.ffi.DeviceInfo
import pt.davidpires.dsot.ffi.PairedDevice
import pt.davidpires.dsot.ffi.SyncOutcome
import pt.davidpires.dsot.ui.common.DsotViewModel
import pt.davidpires.dsot.ui.common.Load

data class Devices(val own: DeviceInfo, val paired: List<PairedDevice>)

class DevicesViewModel(repository: DsotRepository) : DsotViewModel(repository) {
    private val _ticket = MutableStateFlow<String?>(null)
    private val _outcomes = MutableStateFlow(emptyList<SyncOutcome>())

    /** For another device. */
    val ticket: StateFlow<String?> = _ticket.asStateFlow()

    /** Of the last sync. */
    val outcomes: StateFlow<List<SyncOutcome>> = _outcomes.asStateFlow()

    val devices: StateFlow<Load<Devices>> = loaded {
        repository.read { Devices(deviceInfo(), listDevices()) }
    }

    fun setOnline(isOnline: Boolean) = act {
        if (!isOnline) _ticket.value = null
        repository.write { if (isOnline) startNetwork() else stopNetwork() }
    }

    fun createTicket() = act { _ticket.value = repository.read { createPairingTicket() } }

    fun pair(ticket: String, onPaired: () -> Unit) = act {
        _outcomes.value = listOf(repository.write { pairDevice(ticket.trim()) })
        onPaired()
    }

    /** With all devices if there is no [endpointId]. */
    fun sync(endpointId: String? = null) = act {
        _outcomes.value = emptyList()
        _outcomes.value = repository.write { syncNow(endpointId) }
    }

    fun unpair(endpointId: String) = act { repository.write { unpairDevice(endpointId) } }
}

fun describe(outcome: SyncOutcome): String {
    val name = outcome.device.name
    val stats = outcome.stats ?: return "$name: ${outcome.error}"
    return "Synced with $name: ${stats.cellsReceived} changes received, ${stats.cellsSent} sent."
}
