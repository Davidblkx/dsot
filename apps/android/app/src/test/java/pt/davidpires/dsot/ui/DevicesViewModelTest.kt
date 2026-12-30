package pt.davidpires.dsot.ui

import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.advanceUntilIdle
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import pt.davidpires.dsot.ViewModelTest
import pt.davidpires.dsot.ffi.FfiException
import pt.davidpires.dsot.ui.common.valueOrNull
import pt.davidpires.dsot.ui.devices.DevicesViewModel
import pt.davidpires.dsot.ui.devices.describe

@OptIn(ExperimentalCoroutinesApi::class)
class DevicesViewModelTest : ViewModelTest() {
    @Test
    fun `devices are paired, synced and unpaired`() =
        test({ DevicesViewModel(repository) }) { model ->
            watch(model.devices)
            assertEquals(false, model.devices.value.valueOrNull?.own?.online)
            model.setOnline(true)
            advanceUntilIdle()
            assertEquals(true, model.devices.value.valueOrNull?.own?.online)
            model.createTicket()
            advanceUntilIdle()
            assertEquals("ticket", model.ticket.value)

            var isPaired = false
            model.pair(" other\n") { isPaired = true }
            advanceUntilIdle()
            assertTrue(isPaired && called("pairDevice other"))
            assertEquals(
                "Synced with Laptop: 2 changes received, 1 sent.",
                describe(model.outcomes.value.single()),
            )
            model.sync()
            advanceUntilIdle()
            assertEquals("Laptop: offline", describe(model.outcomes.value.single()))
            model.unpair("abc")
            advanceUntilIdle()
            assertEquals(0, model.devices.value.valueOrNull?.paired?.size)

            model.setOnline(false)
            advanceUntilIdle()
            assertNull("a ticket needs the network", model.ticket.value)
        }

    @Test
    fun `a wrong ticket is told and kept`() = test({ DevicesViewModel(repository) }) { model ->
        backend.failure = FfiException.InvalidInput("not a pairing ticket")
        model.pair("x") { error("not paired") }
        advanceUntilIdle()
        assertEquals(listOf("not a pairing ticket"), messages)
    }
}
