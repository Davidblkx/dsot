package pt.davidpires.dsot.ui.common

import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.adaptive.ExperimentalMaterial3AdaptiveApi
import androidx.compose.material3.adaptive.WindowAdaptiveInfo
import androidx.compose.material3.adaptive.currentWindowAdaptiveInfo
import androidx.compose.material3.adaptive.layout.AnimatedPane
import androidx.compose.material3.adaptive.layout.HingePolicy
import androidx.compose.material3.adaptive.layout.ListDetailPaneScaffoldRole
import androidx.compose.material3.adaptive.layout.MutableThreePaneScaffoldState
import androidx.compose.material3.adaptive.layout.PaneAdaptedValue
import androidx.compose.material3.adaptive.layout.PaneScaffoldDirective
import androidx.compose.material3.adaptive.layout.calculatePaneScaffoldDirectiveWithTwoPanesOnMediumWidth
import androidx.compose.material3.adaptive.navigation.BackNavigationBehavior
import androidx.compose.material3.adaptive.navigation.NavigableListDetailPaneScaffold
import androidx.compose.material3.adaptive.navigation.rememberListDetailPaneScaffoldNavigator
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import pt.davidpires.dsot.ui.theme.DsotIcons

/**
 * Two panes from 600 dp on, which includes the inner screen of foldables, and never across the
 * fold, even if it is flat.
 */
@OptIn(ExperimentalMaterial3AdaptiveApi::class)
fun paneDirective(info: WindowAdaptiveInfo): PaneScaffoldDirective =
    calculatePaneScaffoldDirectiveWithTwoPanesOnMediumWidth(info, HingePolicy.AlwaysAvoid)

/**
 * A list next to what was chosen from it, or one after the other if there is no room. The choice is
 * an id and survives folding, rotating and leaving the screen.
 */
@OptIn(ExperimentalMaterial3AdaptiveApi::class)
@Composable
fun ListDetail(
    nothing: String,
    /** Going back leads to what was shown before, as details lead to each other. */
    hasHistory: Boolean = false,
    directive: PaneScaffoldDirective = paneDirective(currentWindowAdaptiveInfo()),
    list: @Composable (selected: String?, open: (String) -> Unit) -> Unit,
    detail: @Composable (id: String, open: (String) -> Unit, close: () -> Unit) -> Unit,
) {
    val navigator = rememberListDetailPaneScaffoldNavigator<String>(directive)
    LaunchedEffect(directive) {
        // By itself, the navigator only shows another number of panes after the next navigation.
        (navigator.scaffoldState as? MutableThreePaneScaffoldState)
            ?.snapTo(navigator.scaffoldValue)
    }
    val scope = rememberCoroutineScope()
    val back =
        if (hasHistory) BackNavigationBehavior.PopUntilContentChange
        else BackNavigationBehavior.PopUntilScaffoldValueChange
    val selected = navigator.currentDestination?.contentKey
    val isAlone =
        navigator.scaffoldValue[ListDetailPaneScaffoldRole.List] == PaneAdaptedValue.Hidden
    val close: () -> Unit = {
        scope.launch {
            if (navigator.canNavigateBack(back)) navigator.navigateBack(back)
            else navigator.navigateTo(ListDetailPaneScaffoldRole.List, null)
        }
    }
    val open: (String) -> Unit = { id ->
        scope.launch { navigator.navigateTo(ListDetailPaneScaffoldRole.Detail, id) }
    }
    NavigableListDetailPaneScaffold(
        navigator,
        listPane = {
            AnimatedPane {
                Column {
                    // The first thing in a new pane gets the focus. In a text field, that would
                    // open the keyboard.
                    Spacer(Modifier.size(1.dp).focusable())
                    list(selected, open)
                }
            }
        },
        detailPane = {
            AnimatedPane {
                if (selected == null) {
                    Box(Modifier.fillMaxSize(), Alignment.Center) { Muted(nothing) }
                } else {
                    Column {
                        if (isAlone) {
                            IconButton(close) { Icon(DsotIcons.Back, "Back") }
                        }
                        detail(selected, open, close)
                    }
                }
            }
        },
        defaultBackBehavior = back,
    )
}
