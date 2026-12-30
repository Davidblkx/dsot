package pt.davidpires.dsot.ui.common

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlin.coroutines.cancellation.CancellationException
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.mapLatest
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import pt.davidpires.dsot.data.DsotRepository
import pt.davidpires.dsot.data.reason

sealed interface Load<out T> {
    data object Loading : Load<Nothing>
    data class Failed(val message: String) : Load<Nothing>
    data class Ready<T>(val value: T) : Load<T>
}

val <T> Load<T>.valueOrNull: T?
    get() = (this as? Load.Ready)?.value

/** The result of [action], or why there is none. */
suspend fun <T> attempt(action: suspend () -> T): Load<T> =
    try {
        Load.Ready(action())
    } catch (e: CancellationException) {
        throw e
    } catch (e: Exception) {
        Load.Failed(e.reason)
    }

abstract class DsotViewModel(protected val repository: DsotRepository) : ViewModel() {
    private val retries = MutableStateFlow(0)
    private val _busy = MutableStateFlow(false)
    private val _messages = Channel<String>(Channel.BUFFERED)

    /** Whether something that was asked for is not done yet. */
    val busy: StateFlow<Boolean> = _busy.asStateFlow()

    /** Shown once, at the bottom of the screen. */
    val messages: Flow<String> = _messages.receiveAsFlow()

    fun retry() = retries.update { it + 1 }

    protected fun say(message: String) {
        _messages.trySend(message)
    }

    /** Data that is loaded again after every change of the library, or if [input] changes. */
    @OptIn(ExperimentalCoroutinesApi::class)
    protected fun <I, T> loaded(input: Flow<I>, fetch: suspend (I) -> T): StateFlow<Load<T>> =
        combine(input, repository.changes, retries) { value, _, _ -> value }
            .mapLatest { value -> attempt { fetch(value) } }
            .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), Load.Loading)

    protected fun <T> loaded(fetch: suspend () -> T): StateFlow<Load<T>> =
        loaded(MutableStateFlow(Unit)) { fetch() }

    /** Do one thing at a time, and tell why it failed. */
    protected fun act(action: suspend () -> Unit): Job? {
        if (!_busy.compareAndSet(expect = false, update = true)) return null
        return viewModelScope.launch {
            try {
                (attempt(action) as? Load.Failed)?.let { say(it.message) }
            } finally {
                _busy.value = false
            }
        }
    }
}
