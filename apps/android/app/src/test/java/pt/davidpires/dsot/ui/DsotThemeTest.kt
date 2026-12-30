package pt.davidpires.dsot.ui

import androidx.compose.ui.graphics.Color
import java.io.File
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import org.junit.Assert.assertEquals
import org.junit.Test
import pt.davidpires.dsot.data.section
import pt.davidpires.dsot.data.text
import pt.davidpires.dsot.ui.theme.DarkPalette
import pt.davidpires.dsot.ui.theme.DsotPalette
import pt.davidpires.dsot.ui.theme.DsotTypography
import pt.davidpires.dsot.ui.theme.LightPalette
import pt.davidpires.dsot.ui.theme.toColorScheme

/** The app looks like `docs/design/tokens.json`, also after somebody changes it. */
class DsotThemeTest {
    private val tokens =
        Json.parseToJsonElement(File("../../../docs/design/tokens.json").readText()).jsonObject

    private fun DsotPalette.named(): Map<String, Color> = mapOf(
        "bg" to bg,
        "surface" to surface,
        "surfaceElevated" to surfaceElevated,
        "border" to border,
        "textPrimary" to textPrimary,
        "textSecondary" to textSecondary,
        "accent" to accent,
        "accentHover" to accentHover,
        "onAccent" to onAccent,
        "success" to success,
        "warning" to warning,
        "error" to error,
        "info" to info,
    )

    private fun colors(tokens: JsonObject): Map<String, Color> =
        tokens.keys.associateWith { name ->
            Color(0xFF000000 or tokens.text(name, "\$value").removePrefix("#").toLong(16))
        }

    @Test
    fun `colors are those of the design tokens`() {
        assertEquals(colors(tokens.section("color", "dark")), DarkPalette.named())
        assertEquals(colors(tokens.section("color", "light")), LightPalette.named())
        assertEquals(DarkPalette.accent, DarkPalette.toColorScheme(isDark = true).primary)
        assertEquals(LightPalette.bg, LightPalette.toColorScheme(isDark = false).background)
    }

    @Test
    fun `text sizes are those of the design tokens`() {
        val sizes = tokens.section("fontSize")
        val styles = with(DsotTypography) {
            mapOf(
                "xs" to bodySmall,
                "sm" to bodyMedium,
                "md" to bodyLarge,
                "lg" to titleLarge,
                "xl" to headlineMedium,
                "xxl" to headlineLarge,
            )
        }
        for ((name, style) in styles) {
            assertEquals(name, sizes.text(name, "\$value"), "${style.fontSize.value.toInt()}px")
        }
    }
}
