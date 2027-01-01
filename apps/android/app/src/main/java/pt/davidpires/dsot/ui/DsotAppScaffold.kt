package pt.davidpires.dsot.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.only
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.adaptive.WindowAdaptiveInfo
import androidx.compose.material3.adaptive.currentWindowAdaptiveInfo
import androidx.compose.material3.adaptive.navigationsuite.NavigationSuiteScaffold
import androidx.compose.material3.adaptive.navigationsuite.NavigationSuiteScaffoldDefaults
import androidx.compose.material3.adaptive.navigationsuite.NavigationSuiteType
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.repeatOnLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import pt.davidpires.dsot.Services
import pt.davidpires.dsot.ffi.TaskInfo
import pt.davidpires.dsot.ui.activity.ActivitySheet
import pt.davidpires.dsot.ui.activity.ActivityViewModel
import pt.davidpires.dsot.ui.activity.WatchActivity
import pt.davidpires.dsot.ui.activity.isRunning
import pt.davidpires.dsot.ui.catalog.CatalogScreen
import pt.davidpires.dsot.ui.common.ActivityButton
import pt.davidpires.dsot.ui.common.LocalActivityButton
import pt.davidpires.dsot.ui.common.LocalMessages
import pt.davidpires.dsot.ui.common.LocalOpenQueues
import pt.davidpires.dsot.ui.common.LocalOpenReport
import pt.davidpires.dsot.ui.common.LocalOpenSettings
import pt.davidpires.dsot.ui.devices.DevicesScreen
import pt.davidpires.dsot.ui.inbox.InboxScreen
import pt.davidpires.dsot.ui.library.LibraryScreen
import pt.davidpires.dsot.ui.player.LocalPlayer
import pt.davidpires.dsot.ui.player.PlayerBar
import pt.davidpires.dsot.ui.player.PlayerController
import pt.davidpires.dsot.ui.player.PlayerStatus
import pt.davidpires.dsot.ui.queue.LocalQueues
import pt.davidpires.dsot.ui.queue.QueueViewModel
import pt.davidpires.dsot.ui.queue.QueuesScreen
import pt.davidpires.dsot.ui.report.ReportIssueDialog
import pt.davidpires.dsot.ui.settings.SettingsScreen
import pt.davidpires.dsot.ui.storage.StorageScreen
import pt.davidpires.dsot.ui.theme.DsotIcons

enum class Destination(val label: String, val icon: ImageVector) {
    Library("Library", DsotIcons.Library),
    Catalog("Catalog", DsotIcons.Catalog),
    Inbox("Inbox", DsotIcons.Inbox),
    Storage("Storage", DsotIcons.Storage),
    Devices("Devices", DsotIcons.Devices),
    Queues("Queues", DsotIcons.Queue),
    Settings("Settings", DsotIcons.Settings),
}

private val AT_THE_TOP = setOf(Destination.Queues, Destination.Settings)

/** A bar at the bottom of phones and closed foldables, and a rail on anything wider. */
fun isBar(type: NavigationSuiteType): Boolean =
    type == NavigationSuiteType.NavigationBar ||
        type == NavigationSuiteType.ShortNavigationBarCompact ||
        type == NavigationSuiteType.ShortNavigationBarMedium

@Composable
fun DsotAppScaffold(
    services: Services,
    windowInfo: WindowAdaptiveInfo = currentWindowAdaptiveInfo(),
) {
    var current by rememberSaveable { mutableStateOf(Destination.Library) }
    var reporting by rememberSaveable { mutableStateOf(false) }
    var showsActivity by rememberSaveable { mutableStateOf(false) }
    val activity = viewModel { ActivityViewModel(services.repository) }
    val tasks by activity.tasks.collectAsStateWithLifecycle()
    WatchActivity(activity, showsActivity)
    val player = viewModel { PlayerController(services.repository, services.connectPlayer) }
    val queues = viewModel { QueueViewModel(services.repository) }
    WatchQueues(queues)
    val states = rememberSaveableStateHolder()
    val type = NavigationSuiteScaffoldDefaults.calculateFromAdaptiveInfo(windowInfo)
    val hasBar = isBar(type)
    BackHandler(current != Destination.Library) { current = Destination.Library }
    NavigationSuiteScaffold(
        layoutType = type,
        navigationSuiteItems = {
            for (destination in Destination.entries) {
                // Five fit into a bar. The others are at the top then.
                if (hasBar && destination in AT_THE_TOP) continue
                item(
                    selected = destination == current,
                    onClick = { current = destination },
                    icon = { Icon(destination.icon, null) },
                    label = { Text(destination.label) },
                )
            }
        },
    ) {
        val openSettings = { current = Destination.Settings }
        CompositionLocalProvider(
            LocalActivityButton provides
                ActivityButton(tasks.count(TaskInfo::isRunning)) { showsActivity = true },
            LocalPlayer provides player,
            LocalQueues provides queues,
            LocalMessages provides queues.messages,
            LocalOpenQueues provides { current = Destination.Queues }.takeIf { hasBar },
            LocalOpenReport provides { reporting = true },
            LocalOpenSettings provides openSettings.takeIf { hasBar && current != Destination.Settings },
        ) {
            AbovePlayer(player, queues, { current = Destination.Queues }) {
                states.SaveableStateProvider(current.name) {
                    if (current == Destination.Queues) QueuesScreen(queues, player)
                    else Content(current, services)
                }
            }
        }
    }
    if (showsActivity) ActivitySheet(activity) { showsActivity = false }
    if (reporting) {
        ReportIssueDialog(
            services,
            screen = current.label,
            openSettings = { current = Destination.Settings },
            onDismiss = { reporting = false },
        )
    }
}

/** Makes room for the player as long as there is a track. */
@Composable
private fun AbovePlayer(
    player: PlayerController,
    queues: QueueViewModel,
    openQueues: () -> Unit,
    content: @Composable () -> Unit,
) {
    val state by player.state.collectAsStateWithLifecycle()
    val isShown = state.status != PlayerStatus.Idle
    val covered = WindowInsets.navigationBars.only(WindowInsetsSides.Bottom)
    Column {
        Box(Modifier.weight(1f).consumeWindowInsets(if (isShown) covered else WindowInsets())) {
            content()
        }
        if (isShown) PlayerBar(state, player, queues, openQueues)
    }
}

/** Shows what other devices did to the queue, while the app can be seen. */
@Composable
private fun WatchQueues(queues: QueueViewModel) {
    val owner = LocalLifecycleOwner.current
    LaunchedEffect(queues, owner) {
        owner.repeatOnLifecycle(Lifecycle.State.STARTED) { queues.watch() }
    }
}

@Composable
private fun Content(destination: Destination, services: Services) {
    when (destination) {
        Destination.Library -> LibraryScreen(services)
        Destination.Catalog -> CatalogScreen(services)
        Destination.Inbox -> InboxScreen(services)
        Destination.Storage -> StorageScreen(services)
        Destination.Devices -> DevicesScreen(services)
        Destination.Settings -> SettingsScreen(services)
        // It needs more than the services.
        Destination.Queues -> Unit
    }
}
