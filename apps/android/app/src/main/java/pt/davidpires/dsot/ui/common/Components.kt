package pt.davidpires.dsot.ui.common

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.FlowRowScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp

/** The content once it is there, or what happens instead. */
@Composable
fun <T> Loaded(
    load: Load<T>,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
    content: @Composable (T) -> Unit,
) {
    when (load) {
        is Load.Ready -> content(load.value)
        Load.Loading -> Box(modifier.fillMaxSize().padding(32.dp), Alignment.TopCenter) {
            CircularProgressIndicator()
        }
        is Load.Failed -> Column(
            modifier.fillMaxSize().padding(24.dp),
            Arrangement.spacedBy(12.dp),
            Alignment.CenterHorizontally,
        ) {
            Text(load.message, color = MaterialTheme.colorScheme.error)
            Button(onRetry) { Text("Try again") }
        }
    }
}

@Composable
fun Section(
    title: String?,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    OutlinedCard(
        modifier.fillMaxWidth(),
        colors = CardDefaults.outlinedCardColors(MaterialTheme.colorScheme.surfaceContainer),
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
    ) {
        Column(Modifier.padding(16.dp), Arrangement.spacedBy(12.dp)) {
            if (title != null) Heading(title)
            content()
        }
    }
}

@Composable
fun Heading(text: String, modifier: Modifier = Modifier) {
    Text(text, modifier.semantics { heading() }, style = MaterialTheme.typography.titleMedium)
}

@Composable
fun Muted(text: String, modifier: Modifier = Modifier) {
    Text(
        text,
        modifier,
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
}

/** Paths, ids and other text for machines. */
@Composable
fun Mono(text: String, modifier: Modifier = Modifier) {
    Text(
        text,
        modifier,
        style = MaterialTheme.typography.bodySmall,
        fontFamily = FontFamily.Monospace,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
}

@Composable
fun Badge(text: String, color: Color = MaterialTheme.colorScheme.onSurfaceVariant) {
    Surface(shape = CircleShape, color = color.copy(alpha = 0.14f), contentColor = color) {
        Text(
            text,
            Modifier.padding(horizontal = 10.dp, vertical = 3.dp),
            style = MaterialTheme.typography.labelMedium,
        )
    }
}

/** Buttons or badges that continue in the next line if there are too many. */
@Composable
fun Wrapping(modifier: Modifier = Modifier, content: @Composable FlowRowScope.() -> Unit) {
    FlowRow(
        modifier,
        Arrangement.spacedBy(8.dp),
        Arrangement.spacedBy(4.dp),
        content = content,
    )
}

@Composable
fun CheckRow(
    label: String,
    checked: Boolean,
    onChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    Row(
        modifier.fillMaxWidth()
            .toggleable(checked, enabled, Role.Checkbox, onValueChange = onChange)
            .padding(vertical = 6.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Checkbox(checked, null, enabled = enabled)
        Text(label, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
    }
}

@Composable
fun Field(
    label: String,
    value: String,
    onChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    hint: String? = null,
    placeholder: String? = null,
    lines: Int = 1,
) {
    OutlinedTextField(
        value,
        onChange,
        modifier.fillMaxWidth(),
        label = { Text(label) },
        placeholder = placeholder?.let { { Text(it) } },
        supportingText = hint?.let { { Text(it) } },
        singleLine = lines == 1,
        minLines = lines,
        maxLines = lines,
    )
}

/** An entry of a list that opens something. */
@Composable
fun EntryRow(title: String, about: String?, isSelected: Boolean = false, onClick: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    ListItem(
        headlineContent = { Text(title, maxLines = 2, overflow = TextOverflow.Ellipsis) },
        modifier = Modifier.clickable(onClick = onClick),
        supportingContent = about?.let { { Text(it) } },
        colors = ListItemDefaults.colors(
            containerColor = if (isSelected) scheme.secondaryContainer else Color.Transparent,
        ),
    )
}

/** A dialog with something to fill in. */
@Composable
fun FormDialog(
    title: String,
    submit: String,
    onDismiss: () -> Unit,
    onSubmit: () -> Unit,
    enabled: Boolean = true,
    content: @Composable ColumnScope.() -> Unit,
) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = {
            Column(
                Modifier.widthIn(max = 560.dp).verticalScroll(rememberScrollState()),
                Arrangement.spacedBy(8.dp),
                content = content,
            )
        },
        confirmButton = { Button(onSubmit, enabled = enabled) { Text(submit) } },
        dismissButton = { TextButton(onDismiss) { Text("Cancel") } },
    )
}

/** A button for what cannot be undone. */
@Composable
fun ConfirmButton(
    label: String,
    title: String,
    text: String,
    onConfirm: () -> Unit,
    enabled: Boolean = true,
) {
    var asking by rememberSaveable { mutableStateOf(false) }
    val red = ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.error)
    TextButton({ asking = true }, enabled = enabled, colors = red) { Text(label) }
    if (!asking) return
    AlertDialog(
        onDismissRequest = { asking = false },
        title = { Text(title) },
        text = { Text(text) },
        confirmButton = {
            val confirm = {
                asking = false
                onConfirm()
            }
            TextButton(confirm, colors = red) { Text(label) }
        },
        dismissButton = { TextButton({ asking = false }) { Text("Cancel") } },
    )
}
