package pt.davidpires.dsot

import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.launchIn
import kotlinx.coroutines.flow.onEach
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Before
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.ui.common.DsotViewModel

/** Runs a view model with a fake library and virtual time. */
@OptIn(ExperimentalCoroutinesApi::class)
abstract class ViewModelTest {
    protected val dispatcher = StandardTestDispatcher()
    protected val backend = FakeDsotBackend()
    protected val repository = DsotRepository(dispatcher) { backend }
    protected val messages = mutableListOf<String>()

    /** Not `backgroundScope`, whose work is ignored by `advanceUntilIdle`. */
    private val screen = CoroutineScope(dispatcher)

    @Before
    fun setMain() = Dispatchers.setMain(dispatcher)

    @After
    fun resetMain() = Dispatchers.resetMain()

    protected fun <M : DsotViewModel> test(model: () -> M, block: suspend TestScope.(M) -> Unit) =
        runTest(dispatcher) {
            val subject = model()
            subject.messages.onEach { messages += it }.launchIn(screen)
            advanceUntilIdle()
            block(subject)
            subject.viewModelScope.cancel()
            screen.cancel()
        }

    /** Like a screen that shows it, as most state is only loaded then. */
    protected fun TestScope.watch(vararg states: StateFlow<*>) {
        states.forEach { it.launchIn(screen) }
        advanceUntilIdle()
    }

    protected fun <T> collect(flow: Flow<T>): List<T> =
        mutableListOf<T>().also { all -> flow.onEach { all += it }.launchIn(screen) }

    /** Whether a call that starts with [text] was made. */
    protected fun called(text: String) = backend.calls.any { it.startsWith(text) }
}
