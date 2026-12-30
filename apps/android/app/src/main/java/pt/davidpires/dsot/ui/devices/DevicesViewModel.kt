package pt.davidpires.dsot.ui.devices

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.ffi.DeviceInfo
import pt.davidpires.dsot.ffi.FfiException
import pt.davidpires.dsot.ffi.LocalDataSummary
import pt.davidpires.dsot.ffi.PairedDevice
import pt.davidpires.dsot.ffi.SyncOutcome
import pt.davidpires.dsot.ui.common.DsotViewModel
import pt.davidpires.dsot.ui.common.Load
import pt.davidpires.dsot.ui.common.plural

data class Devices(val own: DeviceInfo, val paired: List<PairedDevice>)

class DevicesViewModel(repository: DsotRepository) : DsotViewModel(repository) {
    private val _ticket = MutableStateFlow<String?>(null)
    private val _entered = MutableStateFlow("")
    private val _losing = MutableStateFlow<LocalDataSummary?>(null)
    private val _outcomes = MutableStateFlow(emptyList<SyncOutcome>())

    /** For another device. */
    val ticket: StateFlow<String?> = _ticket.asStateFlow()

    /** The ticket of another device. Kept until it was used. */
    val entered: StateFlow<String> = _entered.asStateFlow()

    /** What is lost by pairing, while asking whether that is fine. */
    val losing: StateFlow<LocalDataSummary?> = _losing.asStateFlow()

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

    fun enter(ticket: String) {
        _entered.value = ticket
    }

    /** Join the network of the entered ticket. Asks first if there is a library to [replace]. */
    fun pair(replace: Boolean = false) = act {
        _losing.value = null
        val ticket = _entered.value.trim()
        try {
            _outcomes.value = listOf(repository.write { pairDevice(ticket, replace) })
            _entered.value = ""
        } catch (e: FfiException.LibraryNotEmpty) {
            _losing.value = e.summary
        }
    }

    fun keepLibrary() {
        _losing.value = null
    }

    /** With the whole network if there is no [endpointId]. */
    fun sync(endpointId: String? = null) = act {
        _outcomes.value = emptyList()
        _outcomes.value = repository.write { syncNow(endpointId) }
    }

    fun unpair(endpointId: String) = act { repository.write { unpairDevice(endpointId) } }
}

/** What there is of everything that is lost. */
fun describe(losing: LocalDataSummary): List<String> = listOf(
    Triple(losing.artists, "artist", "artists"),
    Triple(losing.releaseGroups, "release group", "release groups"),
    Triple(losing.releases, "release", "releases"),
    Triple(losing.recordings, "recording", "recordings"),
    Triple(losing.inboxItems, "inbox entry", "inbox entries"),
    Triple(losing.pairedDevices, "paired device", "paired devices"),
).filter { (count) -> count > 0u }.map { (count, one, many) -> plural(count.toInt(), one, many) }

fun describe(outcome: SyncOutcome): String {
    val name = outcome.device.name
    val stats = outcome.stats ?: return "$name: ${outcome.error}"
    return "Synced with $name: ${stats.cellsReceived} changes received, ${stats.cellsSent} sent."
}
