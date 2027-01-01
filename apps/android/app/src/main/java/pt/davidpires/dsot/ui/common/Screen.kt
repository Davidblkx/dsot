package pt.davidpires.dsot.ui.common

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.emptyFlow
import kotlinx.coroutines.flow.merge
import pt.davidpires.dsot.ui.theme.DsotIcons

/** Opens the settings if the navigation has no room for them. */
val LocalOpenSettings = compositionLocalOf<(() -> Unit)?> { null }

/** Opens the queues if the navigation has no room for them. */
val LocalOpenQueues = compositionLocalOf<(() -> Unit)?> { null }

/** What to say on any screen. */
val LocalMessages = compositionLocalOf<Flow<String>> { emptyFlow() }

/** Opens the form to report an issue. */
val LocalOpenReport = compositionLocalOf<(() -> Unit)?> { null }

/** Opens what DSOT is doing. */
data class ActivityButton(val running: Int, val open: () -> Unit)

val LocalActivityButton = compositionLocalOf<ActivityButton?> { null }

@Composable
private fun OpenActivity(button: ActivityButton) {
    val running = button.running
    IconButton(button.open) {
        BadgedBox({ if (running > 0) Badge { Text("$running") } }) {
            Icon(DsotIcons.Activity, if (running > 0) "Activity, $running running" else "Activity")
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Screen(
    title: String,
    messages: Flow<String>,
    actions: @Composable RowScope.() -> Unit = {},
    button: @Composable () -> Unit = {},
    content: @Composable () -> Unit,
) {
    val snackbars = remember { SnackbarHostState() }
    val others = LocalMessages.current
    LaunchedEffect(messages, others) { merge(messages, others).collect { snackbars.showSnackbar(it) } }
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(title) },
                actions = {
                    actions()
                    LocalActivityButton.current?.let { OpenActivity(it) }
                    LocalOpenReport.current?.let { open ->
                        IconButton(open) { Icon(DsotIcons.Report, "Report an issue") }
                    }
                    LocalOpenSettings.current?.let { open ->
                        IconButton(open) { Icon(DsotIcons.Settings, "Settings") }
                    }
                },
            )
        },
        snackbarHost = { SnackbarHost(snackbars) },
        floatingActionButton = button,
    ) { padding ->
        Box(Modifier.padding(padding).consumeWindowInsets(padding).imePadding()) { content() }
    }
}

/** Content that scrolls and is not wider than what is easy to read. */
@Composable
fun Page(content: @Composable ColumnScope.() -> Unit) {
    Box(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), Alignment.TopCenter) {
        Column(
            Modifier.widthIn(max = 840.dp).padding(16.dp).padding(bottom = 80.dp),
            Arrangement.spacedBy(16.dp),
            content = content,
        )
    }
}
