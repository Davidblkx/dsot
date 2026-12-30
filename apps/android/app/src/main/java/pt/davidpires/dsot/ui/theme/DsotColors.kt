package pt.davidpires.dsot.ui.theme

import androidx.compose.material3.ColorScheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color

/** The colors of `docs/design/tokens.json`. `DsotThemeTest` checks that they are the same. */
@Immutable
data class DsotPalette(
    val bg: Color,
    val surface: Color,
    val surfaceElevated: Color,
    val border: Color,
    val textPrimary: Color,
    val textSecondary: Color,
    val accent: Color,
    val accentHover: Color,
    val onAccent: Color,
    val success: Color,
    val warning: Color,
    val error: Color,
    val info: Color,
)

val DarkPalette = DsotPalette(
    bg = Color(0xFF171412),
    surface = Color(0xFF1F1B18),
    surfaceElevated = Color(0xFF2B2521),
    border = Color(0xFF40372F),
    textPrimary = Color(0xFFF3ECE4),
    textSecondary = Color(0xFFB8AB9D),
    accent = Color(0xFFE0A13A),
    accentHover = Color(0xFFEFB95F),
    onAccent = Color(0xFF1F1503),
    success = Color(0xFF8CBF78),
    warning = Color(0xFFE8BD5A),
    error = Color(0xFFF08A75),
    info = Color(0xFF8BB8D6),
)

val LightPalette = DsotPalette(
    bg = Color(0xFFF8F3EC),
    surface = Color(0xFFFFFDF9),
    surfaceElevated = Color(0xFFF0E8DC),
    border = Color(0xFFD9CCBB),
    textPrimary = Color(0xFF2A231D),
    textSecondary = Color(0xFF64584C),
    accent = Color(0xFF8A5600),
    accentHover = Color(0xFF6D4300),
    onAccent = Color(0xFFFFFFFF),
    success = Color(0xFF35692A),
    warning = Color(0xFF7D5200),
    error = Color(0xFFA5311F),
    info = Color(0xFF28587A),
)

/** Material components take all of their colors from here. */
fun DsotPalette.toColorScheme(isDark: Boolean): ColorScheme {
    val base = if (isDark) darkColorScheme() else lightColorScheme()
    return base.copy(
        primary = accent,
        onPrimary = onAccent,
        primaryContainer = surfaceElevated,
        onPrimaryContainer = accentHover,
        inversePrimary = accent,
        secondary = textSecondary,
        onSecondary = bg,
        secondaryContainer = surfaceElevated,
        onSecondaryContainer = accent,
        tertiary = info,
        onTertiary = bg,
        tertiaryContainer = surfaceElevated,
        onTertiaryContainer = info,
        background = bg,
        onBackground = textPrimary,
        surface = bg,
        onSurface = textPrimary,
        surfaceVariant = surfaceElevated,
        onSurfaceVariant = textSecondary,
        surfaceTint = accent,
        inverseSurface = textPrimary,
        inverseOnSurface = bg,
        error = error,
        onError = bg,
        errorContainer = surfaceElevated,
        onErrorContainer = error,
        outline = textSecondary,
        outlineVariant = border,
        surfaceBright = surfaceElevated,
        surfaceDim = bg,
        surfaceContainerLowest = bg,
        surfaceContainerLow = surface,
        surfaceContainer = surface,
        surfaceContainerHigh = surfaceElevated,
        surfaceContainerHighest = surfaceElevated,
    )
}
