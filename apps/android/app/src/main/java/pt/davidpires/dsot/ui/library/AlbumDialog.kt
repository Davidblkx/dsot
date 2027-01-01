package pt.davidpires.dsot.ui.library

import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.InputChip
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import pt.davidpires.dsot.ui.common.EntryRow
import pt.davidpires.dsot.ui.common.Field
import pt.davidpires.dsot.ui.common.FormDialog
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Wrapping
import pt.davidpires.dsot.ui.common.valueOrNull
import pt.davidpires.dsot.ui.theme.DsotIcons

/** Keeps what is typed while the screen is rotated. */
private val FORM_SAVER = listSaver<AlbumForm, Any>(
    { listOf(it.title, it.year, it.type, ArrayList(it.composers), ArrayList(it.contributors)) },
    { (title, year, type, composers, contributors) ->
        val ids = { list: Any -> (list as List<*>).filterIsInstance<String>() }
        AlbumForm(title as String, year as String, type as String, ids(composers), ids(contributors))
    },
)

@Composable
fun AlbumDialog(model: AlbumViewModel, facts: AlbumFacts, onDismiss: () -> Unit) {
    val people by model.people.collectAsStateWithLifecycle()
    var form by rememberSaveable(stateSaver = FORM_SAVER) { mutableStateOf(AlbumForm(facts)) }
    val submit = {
        onDismiss()
        model.save(facts, form)
        Unit
    }
    FormDialog("Edit album", "Save", onDismiss, submit, enabled = form.isValid) {
        AlbumFields(facts, people.valueOrNull, form) { form = it }
    }
}

@Composable
internal fun AlbumFields(
    facts: AlbumFacts,
    people: People?,
    form: AlbumForm,
    onChange: (AlbumForm) -> Unit,
) {
    Field("Title", form.title, { onChange(form.copy(title = it)) })
    Field(
        "Original year",
        form.year,
        { onChange(form.copy(year = it)) },
        hint = "When the music first came out. Without it, the earliest release counts.",
    )
    Muted("Type")
    Wrapping {
        for ((value, name) in mapOf(form.type to form.type) + ALBUM_TYPES) {
            FilterChip(value == form.type, { onChange(form.copy(type = value)) }, { Text(name) })
        }
    }
    PeoplePicker(
        "Composers",
        "Add composer",
        people?.composers.orEmpty().associate { it.id to named(it.name, it.disambiguation) } +
            facts.composers.associate { it.id to it.name },
        form.composers,
    ) { onChange(form.copy(composers = it)) }
    PeoplePicker(
        "Contributing artists",
        "Add artist",
        people?.artists.orEmpty().filter { it.id != facts.album.artistId }
            .associate { it.id to named(it.name, it.disambiguation) } +
            facts.contributors.associate { it.id to it.name },
        form.contributors,
    ) { onChange(form.copy(contributors = it)) }
}

private fun named(name: String, note: String?) = if (note == null) name else "$name ($note)"

/** As a library can have thousands of artists, they are found by typing a part of the name. */
@Composable
private fun PeoplePicker(
    title: String,
    label: String,
    people: Map<String, String>,
    chosen: List<String>,
    onChange: (List<String>) -> Unit,
) {
    var text by rememberSaveable { mutableStateOf("") }
    Muted(title)
    Wrapping {
        for (id in chosen) {
            val name = people[id] ?: id
            InputChip(
                true,
                { onChange(chosen - id) },
                { Text(name) },
                trailingIcon = { Icon(DsotIcons.Close, "Remove $name") },
            )
        }
    }
    Field(label, text, { text = it }, placeholder = "Type a name")
    if (text.isBlank()) return
    val found = people.filter { (id, name) -> id !in chosen && name.contains(text.trim(), true) }
    if (found.isEmpty()) Muted("Nobody else has this name in the library.")
    for ((id, name) in found.entries.take(MAX_SUGGESTIONS)) {
        EntryRow(name, null) {
            onChange(chosen + id)
            text = ""
        }
    }
}

private const val MAX_SUGGESTIONS = 5
