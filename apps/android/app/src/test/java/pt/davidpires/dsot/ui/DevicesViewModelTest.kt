package pt.davidpires.dsot.ui

import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.advanceUntilIdle
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import pt.davidpires.dsot.ViewModelTest
import pt.davidpires.dsot.ffi.FfiException
import pt.davidpires.dsot.ffi.LocalDataSummary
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

            model.enter(" other\n")
            model.pair()
            advanceUntilIdle()
            assertTrue(called("pairDevice other false"))
            assertEquals("", model.entered.value)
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
        model.enter("x")
        model.pair()
        advanceUntilIdle()
        assertEquals(listOf("not a pairing ticket"), messages)
        assertEquals("x", model.entered.value)
    }

    @Test
    fun `a library is only replaced after a confirmation`() =
        test({ DevicesViewModel(repository) }) { model ->
            backend.losing = LocalDataSummary(2u, 0u, 1u, 0u, 1u, 0u)
            model.enter("other")
            model.pair()
            advanceUntilIdle()
            val expected = listOf("2 artists", "1 release", "1 inbox entry")
            assertEquals(expected, model.losing.value?.let(::describe))
            assertEquals("asked in a dialog instead", emptyList<String>(), messages)
            model.keepLibrary()
            assertNull(model.losing.value)
            assertEquals("other", model.entered.value)
            assertEquals(emptyList<Any>(), model.outcomes.value)

            model.pair()
            advanceUntilIdle()
            model.pair(replace = true)
            advanceUntilIdle()
            assertNull(model.losing.value)
            assertEquals("", model.entered.value)
            val tries = backend.calls.filter { it.startsWith("pairDevice") }
            val refused = "pairDevice other false"
            assertEquals(listOf(refused, refused, "pairDevice other true"), tries)
        }
}
