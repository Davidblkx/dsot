package pt.davidpires.dsot.ui

import androidx.compose.material3.adaptive.ExperimentalMaterial3AdaptiveApi
import androidx.compose.material3.adaptive.HingeInfo
import androidx.compose.material3.adaptive.Posture
import androidx.compose.material3.adaptive.WindowAdaptiveInfo
import androidx.compose.material3.adaptive.navigationsuite.NavigationSuiteScaffoldDefaults
import androidx.compose.ui.geometry.Rect
import androidx.window.core.layout.WindowSizeClass
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import pt.davidpires.dsot.ui.common.paneDirective

@OptIn(ExperimentalMaterial3AdaptiveApi::class)
class PaneDirectiveTest {
    private fun window(width: Int, height: Int, posture: Posture = Posture()) =
        WindowAdaptiveInfo(WindowSizeClass(width, height), posture)

    /** The fold of an open Z Fold, which is flat and does not separate anything. */
    private val crease = HingeInfo(
        bounds = Rect(336f, 0f, 337f, 841f),
        isFlat = true,
        isVertical = true,
        isSeparating = false,
        isOccluding = false,
    )

    @Test
    fun `there are two panes from the inner screen of foldables on`() {
        assertEquals(1, paneDirective(window(0, 900)).maxHorizontalPartitions)
        assertEquals(2, paneDirective(window(600, 480)).maxHorizontalPartitions)
        assertEquals(2, paneDirective(window(840, 480)).maxHorizontalPartitions)
    }

    @Test
    fun `panes do not cross the fold`() {
        val directive = paneDirective(window(600, 480, Posture(hingeList = listOf(crease))))
        assertEquals(listOf(crease.bounds), directive.excludedBounds)
    }

    @Test
    fun `the navigation is a bar on narrow screens and at the bottom of a half open device`() {
        val type = { info: WindowAdaptiveInfo ->
            NavigationSuiteScaffoldDefaults.calculateFromAdaptiveInfo(info)
        }
        assertTrue(isBar(type(window(0, 900))))
        assertTrue(isBar(type(window(600, 480, Posture(isTabletop = true)))))
        assertFalse(isBar(type(window(600, 480))))
        assertFalse(isBar(type(window(840, 480))))
    }
}
