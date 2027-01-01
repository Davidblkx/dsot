package pt.davidpires.dsot.ui.library

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import pt.davidpires.dsot.ui.common.Field
import pt.davidpires.dsot.ui.common.FormDialog

@Composable
fun PersonDialog(
    title: String,
    initial: PersonForm,
    onDismiss: () -> Unit,
    onSubmit: (PersonForm) -> Unit,
) {
    var name by rememberSaveable { mutableStateOf(initial.name) }
    var sortName by rememberSaveable { mutableStateOf(initial.sortName) }
    var disambiguation by rememberSaveable { mutableStateOf(initial.disambiguation) }
    val submit = {
        onDismiss()
        onSubmit(PersonForm(name, sortName, disambiguation))
    }
    FormDialog(title, "Save", onDismiss, submit, enabled = name.isNotBlank()) {
        Field("Name", name, { name = it })
        Field("Sort name", sortName, { sortName = it }, placeholder = "Chopin, Frédéric")
        Field(
            "Disambiguation",
            disambiguation,
            { disambiguation = it },
            hint = "Tells people with the same name apart.",
        )
    }
}

