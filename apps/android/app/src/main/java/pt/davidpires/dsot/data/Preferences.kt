package pt.davidpires.dsot.data

import android.content.SharedPreferences
import androidx.core.content.edit
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

enum class ThemeMode { Dark, Light, System }

/** What the library lists. */
enum class LibraryTab { Artists, Albums, Composers, Playlists }

data class Appearance(
    val theme: ThemeMode = ThemeMode.Dark,
    /** Colors of the wallpaper instead of those of DSOT. */
    val dynamicColor: Boolean = false,
    /** Cards instead of rows. */
    val libraryGrid: Boolean = false,
    val libraryTab: LibraryTab = LibraryTab.Artists,
)

/** What only matters to the app on this device, so it is not in `config.toml`. */
class AppearanceStore(private val preferences: SharedPreferences) {
    private val _appearance = MutableStateFlow(
        Appearance(
            theme = ThemeMode.entries.find { it.name == preferences.getString(THEME, null) }
                ?: ThemeMode.Dark,
            dynamicColor = preferences.getBoolean(DYNAMIC, false),
            libraryGrid = preferences.getBoolean(GRID, false),
            libraryTab = LibraryTab.entries.find { it.name == preferences.getString(TAB, null) }
                ?: LibraryTab.Artists,
        ),
    )
    val appearance: StateFlow<Appearance> = _appearance.asStateFlow()

    fun set(appearance: Appearance) {
        preferences.edit {
            putString(THEME, appearance.theme.name)
            putBoolean(DYNAMIC, appearance.dynamicColor)
            putBoolean(GRID, appearance.libraryGrid)
            putString(TAB, appearance.libraryTab.name)
        }
        _appearance.value = appearance
    }

    private companion object {
        const val THEME = "theme"
        const val DYNAMIC = "dynamic_color"
        const val GRID = "library_grid"
        const val TAB = "library_tab"
    }
}
