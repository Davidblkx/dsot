package pt.davidpires.dsot.ui.theme

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp

/** The icons of the web interface, see `apps/web/src/components/Icon.svelte`. */
object DsotIcons {
    val Library = icon("Library", "M4 19V5m5 14V5m4.5.5 4.5 13M4 5h5v14H4z")
    val Catalog = icon("Catalog", "M12 3v12m0 0-4-4m4 4 4-4M4 19h16")
    val Inbox = icon("Inbox", "M4 13 7 5h10l3 8v6H4zm0 0h5l1.5 3h3L15 13h5")
    val Storage = icon("Storage", "M4 6h16v5H4zm0 7h16v5H4zM7.5 8.5h.01m-.01 7h.01")
    val Devices = icon("Devices", "M3 6h13v9H3zm6 9v3m-3 0h6m4-9h5v10h-5z")
    val Settings = icon("Settings", "M4 7h9m5 0h2M4 17h2m5 0h9M15.5 4.5v5m-7 5v5")
    val Report = icon("Report", "M5 21V4m0 0h14l-3 4.5 3 4.5H5")
    val Activity = icon("Activity", "M3 12h4l3-8 4 16 3-8h4")
    val Rows = icon("Rows", "M4 6h16M4 12h16M4 18h16")
    val Grid = icon("Grid", "M4 4h6v6H4zm10 0h6v6h-6zM4 14h6v6H4zm10 0h6v6h-6z")
    val Merge = icon("Merge", "M6 4c0 6 6 5 6 10v6m6-16c0 6-6 5-6 10m-3 3 3 3 3-3")
    val Search =
        icon("Search", "M10.5 4a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13m4.8 11.3L20 20")
    val Add = icon("Add", "M12 5v14M5 12h14")
    val Back = icon("Back", "M20 12H4m0 0 6-6m-6 6 6 6", autoMirror = true)
    val Close = icon("Close", "M6 6l12 12M18 6 6 18")
    val Play = icon("Play", "M7 4.5v15l12-7.5z")
    val Pause = icon("Pause", "M8.5 5v14m7-14v14")
    val Stop = icon("Stop", "M6 6h12v12H6z")
    val Previous = icon("Previous", "M7 5v14M18 5.5v13L9 12z")
    val Next = icon("Next", "M17 5v14M6 5.5v13l9-6.5z")
    val Loop = icon(
        "Loop",
        "M17 2.5 20.5 6 17 9.5M20 6H7a3.5 3.5 0 0 0-3.5 3.5V12" +
            "M7 21.5 3.5 18 7 14.5M4 18h13a3.5 3.5 0 0 0 3.5-3.5V12",
    )
    val Queue = icon("Queue", "M4 6h16M4 11h16M4 16h7m4-1.5v6l5-3z")
    val More = icon("More", "M5 12h.01M12 12h.01M19 12h.01")
    val Handle = icon("Handle", "M5 9h14M5 15h14")
    val Expand = icon("Expand", "M6 9l6 6 6-6")
    val Collapse = icon("Collapse", "M6 15l6-6 6 6")
}

private fun icon(name: String, path: String, autoMirror: Boolean = false): ImageVector =
    ImageVector.Builder(name, 24.dp, 24.dp, 24f, 24f, autoMirror = autoMirror)
        .addPath(
            pathData = addPathNodes(path),
            stroke = SolidColor(Color.Black),
            strokeLineWidth = 1.7f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        )
        .build()
