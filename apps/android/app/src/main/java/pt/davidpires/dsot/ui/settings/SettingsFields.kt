package pt.davidpires.dsot.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedSecureTextField
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.flow.drop
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import pt.davidpires.dsot.data.at
import pt.davidpires.dsot.data.flag
import pt.davidpires.dsot.data.isNothing
import pt.davidpires.dsot.data.text
import pt.davidpires.dsot.ui.common.Field
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Wrapping
import pt.davidpires.dsot.ui.common.valueOrNull

/** Inputs for the setting at a path of the configuration. */
class Editor(val config: JsonObject, val model: SettingsViewModel) {
    @Composable
    fun TextSetting(
        label: String,
        vararg path: String,
        hint: String? = null,
        placeholder: String? = null,
    ) = Field(label, config.text(*path), { model.set(it, *path) }, hint = hint, placeholder = placeholder)

    @Composable
    fun Toggle(label: String, vararg path: String, hint: String? = null) =
        SwitchRow(label, config.flag(*path), hint) { model.set(it, *path) }

    /** Only complete numbers from [min] to [max] get into the configuration. */
    @Composable
    fun Number(
        label: String,
        vararg path: String,
        min: Long = 0,
        max: Long = 65_535,
        hint: String? = null,
    ) {
        val current = config.text(*path)
        var text by remember(current) { mutableStateOf(current) }
        val isValid = text.toLongOrNull()?.let { it in min..max } ?: false
        OutlinedTextField(
            text,
            { typed ->
                text = typed
                val number = typed.toLongOrNull()?.takeIf { it in min..max }
                if (number != null) model.set(JsonPrimitive(number), *path)
            },
            Modifier.fillMaxWidth(),
            label = { Text(label) },
            supportingText = hint?.let { { Text(it) } },
            isError = !isValid,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
            singleLine = true,
        )
    }

    /** A number that people read in another unit. [parse] is `null` if it is not one. */
    @Composable
    fun Converted(
        label: String,
        vararg path: String,
        hint: String,
        show: (String) -> String,
        parse: (String) -> Long?,
    ) {
        val current = config.text(*path)
        var text by remember { mutableStateOf(show(current)) }
        // Changed from outside, not by typing "1." on the way to "1.5".
        if (parse(text)?.toString() != current && parse(text) != null) text = show(current)
        OutlinedTextField(
            text,
            { typed ->
                text = typed
                parse(typed)?.let { model.set(JsonPrimitive(it), *path) }
            },
            Modifier.fillMaxWidth(),
            label = { Text(label) },
            supportingText = { Text(hint) },
            isError = parse(text) == null,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
            singleLine = true,
        )
    }

    @Composable
    fun Choice(
        label: String,
        options: Map<String, String>,
        vararg path: String,
        onChoose: (String) -> Unit = { model.set(it, *path) },
    ) {
        val current = config.text(*path)
        Column {
            Muted(label)
            Wrapping {
                for ((value, name) in options) {
                    FilterChip(value == current, { onChoose(value) }, { Text(name) })
                }
            }
        }
    }

    /** What is in the configuration now, with nothing instead of a saved secret. */
    private fun latest(path: Array<out String>): String {
        val now = model.state.value.valueOrNull?.edited ?: config
        return if (ConfigPatchBuilder.isHidden(now.at(*path))) "" else now.text(*path)
    }

    /** A saved secret is never shown. It can be replaced or removed. */
    @Composable
    fun Secret(label: String, vararg path: String, hint: String? = null) {
        val value = config.at(*path)
        val isSaved = ConfigPatchBuilder.isHidden(value)
        val current = if (isSaved) "" else config.text(*path)
        val input = rememberTextFieldState(current)
        // Saving, discarding or removing changes it from outside.
        LaunchedEffect(current) {
            if (input.text.toString() != current) input.setTextAndPlaceCursorAtEnd(current)
        }
        LaunchedEffect(input) {
            snapshotFlow { input.text.toString() }.drop(1).collect { typed ->
                if (typed != latest(path)) model.set(typed, *path)
            }
        }
        OutlinedSecureTextField(
            input,
            Modifier.fillMaxWidth(),
            label = { Text(label) },
            placeholder = { if (isSaved) Text("Saved. Type to replace it.") },
            supportingText = hint?.let { { Text(it) } },
        )
        if (isSaved) TextButton({ model.set(JsonNull, *path) }) { Text("Remove $label") }
        else if (value.isNothing()) Muted("$label is not set.")
    }
}

@Composable
fun SwitchRow(
    label: String,
    checked: Boolean,
    hint: String? = null,
    enabled: Boolean = true,
    onChange: (Boolean) -> Unit,
) {
    Row(
        Modifier.fillMaxWidth()
            .toggleable(checked, enabled, Role.Switch, onValueChange = onChange),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(label, style = MaterialTheme.typography.bodyLarge)
            hint?.let { Muted(it) }
        }
        Switch(checked, null, enabled = enabled)
    }
}

/** Text that is only applied when a button is pressed. */
@Composable
fun AddRow(label: String, buttons: Map<String, (String) -> Unit>, isValid: (String) -> Boolean) {
    var text by rememberSaveable { mutableStateOf("") }
    Field(label, text, { text = it }, placeholder = "Letters, digits, - and _")
    Wrapping {
        for ((name, add) in buttons) {
            val submit = {
                add(text)
                text = ""
            }
            TextButton(submit, enabled = isValid(text)) { Text(name) }
        }
    }
}
