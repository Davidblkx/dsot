package pt.davidpires.dsot.ui.inbox

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import pt.davidpires.dsot.ffi.InboxItem
import pt.davidpires.dsot.ffi.InboxStatus
import pt.davidpires.dsot.ffi.WaitingAlbum
import pt.davidpires.dsot.ui.common.Badge
import pt.davidpires.dsot.ui.common.ConfirmButton
import pt.davidpires.dsot.ui.common.Field
import pt.davidpires.dsot.ui.common.FormDialog
import pt.davidpires.dsot.ui.common.Mono
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Page
import pt.davidpires.dsot.ui.common.Section
import pt.davidpires.dsot.ui.common.Wrapping
import pt.davidpires.dsot.ui.theme.LocalPalette

@Composable
fun InboxPane(model: InboxViewModel, item: InboxItem, close: () -> Unit) {
    val busy by model.busy.collectAsStateWithLifecycle()
    Page {
        Text(item.album?.title ?: item.content, style = MaterialTheme.typography.headlineSmall)
        Wrapping {
            Badge(item.kind)
            StatusBadge(item.status)
        }
        item.album?.let { album ->
            Mono(album.sourceDir)
            if (!album.isHere) Muted("The files are not on this device.")
            if (item.status == InboxStatus.PENDING) {
                Suggestions(album, busy) { model.importSuggestion(item, it) }
            }
        }
        Actions(model, item, busy, close)
    }
}

@Composable
private fun StatusBadge(status: InboxStatus) {
    val palette = LocalPalette.current
    when (status) {
        InboxStatus.PENDING -> Badge("pending", palette.warning)
        InboxStatus.RESOLVED -> Badge("resolved", palette.success)
        InboxStatus.FAILED -> Badge("failed", palette.error)
        InboxStatus.UNKNOWN -> Badge("unknown")
    }
}

@Composable
private fun Suggestions(album: WaitingAlbum, busy: Boolean, onImport: (String) -> Unit) {
    if (album.suggestions.isEmpty()) return
    Section("Suggested releases") {
        for (ref in album.suggestions) {
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Mono(ref, Modifier.weight(1f))
                OutlinedButton({ onImport(ref) }, enabled = !busy) { Text("Import & resolve") }
            }
        }
    }
}

@Composable
private fun Actions(model: InboxViewModel, item: InboxItem, busy: Boolean, close: () -> Unit) {
    var resolving by rememberSaveable { mutableStateOf(false) }
    Wrapping {
        if (item.status == InboxStatus.PENDING) {
            Button({ resolving = true }, enabled = !busy) { Text("Resolve…") }
            TextButton({ model.fail(item.id) }, enabled = !busy) { Text("Mark as failed") }
        } else {
            TextButton({ model.reopen(item.id) }, enabled = !busy) { Text("Reopen") }
        }
        ConfirmButton(
            label = "Delete",
            title = "Delete this entry?",
            text = "It disappears on all of your devices. Files are not deleted.",
            onConfirm = {
                close()
                model.delete(item.id)
            },
            enabled = !busy,
        )
    }
    if (resolving) {
        ResolveDialog(model, item) {
            resolving = false
            model.forgetTargets()
        }
    }
}

@Composable
private fun ResolveDialog(model: InboxViewModel, item: InboxItem, onDismiss: () -> Unit) {
    val targets by model.targets.collectAsStateWithLifecycle()
    var query by rememberSaveable { mutableStateOf("") }
    var chosen by remember(targets) { mutableStateOf(targets?.firstOrNull()) }
    val submit = {
        chosen?.let { model.resolve(item.id, it) }
        onDismiss()
    }
    FormDialog("Resolve", "Resolve", onDismiss, submit, enabled = chosen != null) {
        Muted("Choose what this entry became in your library.")
        Field("Title or name", query, { query = it })
        TextButton({ model.findTargets(query) }, enabled = query.isNotBlank()) { Text("Search") }
        if (targets?.isEmpty() == true) Muted("Nothing found.")
        for (target in targets.orEmpty()) {
            Row(
                Modifier.fillMaxWidth()
                    .selectable(target == chosen, role = Role.RadioButton) { chosen = target }
                    .padding(vertical = 8.dp),
                Arrangement.spacedBy(12.dp),
                Alignment.CenterVertically,
            ) {
                RadioButton(target == chosen, null)
                Text(target.label)
            }
        }
    }
}
