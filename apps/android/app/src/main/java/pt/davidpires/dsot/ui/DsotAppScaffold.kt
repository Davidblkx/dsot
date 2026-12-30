package pt.davidpires.dsot.ui

import androidx.activity.compose.BackHandler
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.adaptive.WindowAdaptiveInfo
import androidx.compose.material3.adaptive.currentWindowAdaptiveInfo
import androidx.compose.material3.adaptive.navigationsuite.NavigationSuiteScaffold
import androidx.compose.material3.adaptive.navigationsuite.NavigationSuiteScaffoldDefaults
import androidx.compose.material3.adaptive.navigationsuite.NavigationSuiteType
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.vector.ImageVector
import pt.davidpires.dsot.Services
import pt.davidpires.dsot.ui.catalog.CatalogScreen
import pt.davidpires.dsot.ui.common.LocalOpenReport
import pt.davidpires.dsot.ui.common.LocalOpenSettings
import pt.davidpires.dsot.ui.devices.DevicesScreen
import pt.davidpires.dsot.ui.inbox.InboxScreen
import pt.davidpires.dsot.ui.library.LibraryScreen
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
    Settings("Settings", DsotIcons.Settings),
}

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
    val states = rememberSaveableStateHolder()
    val type = NavigationSuiteScaffoldDefaults.calculateFromAdaptiveInfo(windowInfo)
    val hasBar = isBar(type)
    BackHandler(current != Destination.Library) { current = Destination.Library }
    NavigationSuiteScaffold(
        layoutType = type,
        navigationSuiteItems = {
            for (destination in Destination.entries) {
                // Five fit into a bar. The settings are at the top then.
                if (hasBar && destination == Destination.Settings) continue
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
            LocalOpenReport provides { reporting = true },
            LocalOpenSettings provides openSettings.takeIf { hasBar && current != Destination.Settings },
        ) {
            states.SaveableStateProvider(current.name) { Content(current, services) }
        }
    }
    if (reporting) {
        ReportIssueDialog(
            services,
            screen = current.label,
            openSettings = { current = Destination.Settings },
            onDismiss = { reporting = false },
        )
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
    }
}
