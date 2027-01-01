package pt.davidpires.dsot.ui.library

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import pt.davidpires.dsot.ui.common.ConfirmButton
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Page
import pt.davidpires.dsot.ui.common.Wrapping

@Composable
fun ComposerPane(
    model: ComposerViewModel,
    id: String,
    open: (String) -> Unit,
    close: () -> Unit,
) {
    val loaded by model.composer.collectAsStateWithLifecycle()
    val busy by model.busy.collectAsStateWithLifecycle()
    var editing by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(id) { model.show(id) }
    Shown(loaded, { it.composer.id == id }, model::retry) { details ->
        val composer = details.composer
        Page {
            Text(composer.name, style = MaterialTheme.typography.headlineMedium)
            Muted(listOfNotNull("Composer", composer.disambiguation).joinToString(" · "))
            Wrapping {
                TextButton({ editing = true }) { Text("Edit") }
                ConfirmButton(
                    label = "Delete",
                    title = "Delete ${composer.name}?",
                    text = "The composer disappears on all of your devices. The albums stay.",
                    onConfirm = { model.delete(id, close) },
                    enabled = !busy,
                )
            }
            AlbumSection("Albums", details.albums, open)
            if (details.albums.isEmpty()) {
                Muted("No albums yet. Open one and choose this composer with \u201cEdit album\u201d.")
            }
        }
        if (editing) {
            val form = PersonForm(
                composer.name,
                composer.sortName.orEmpty(),
                composer.disambiguation.orEmpty(),
            )
            PersonDialog("Edit composer", form, { editing = false }) { model.update(id, it) }
        }
    }
}
