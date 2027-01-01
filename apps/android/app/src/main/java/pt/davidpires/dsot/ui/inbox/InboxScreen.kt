package pt.davidpires.dsot.ui.inbox

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.PrimaryTabRow
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import pt.davidpires.dsot.Services
import pt.davidpires.dsot.ffi.InboxItem
import pt.davidpires.dsot.ffi.InboxStatus
import pt.davidpires.dsot.ui.common.EntryRow
import pt.davidpires.dsot.ui.common.Field
import pt.davidpires.dsot.ui.common.FormDialog
import pt.davidpires.dsot.ui.common.ListDetail
import pt.davidpires.dsot.ui.common.Loaded
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Screen
import pt.davidpires.dsot.ui.common.Wrapping
import pt.davidpires.dsot.ui.common.valueOrNull
import pt.davidpires.dsot.ui.theme.DsotIcons

private val TABS = listOf(
    InboxStatus.PENDING to "Pending",
    InboxStatus.RESOLVED to "Resolved",
    InboxStatus.FAILED to "Failed",
)

@Composable
fun InboxScreen(services: Services) {
    val model = viewModel { InboxViewModel(services.repository, services.imports) }
    val items by model.items.collectAsStateWithLifecycle()
    var capturing by rememberSaveable { mutableStateOf(false) }
    Screen(
        title = "Inbox",
        messages = model.messages,
        button = {
            ExtendedFloatingActionButton(
                text = { Text("Add entry") },
                icon = { Icon(DsotIcons.Add, "Add entry") },
                onClick = { capturing = true },
            )
        },
    ) {
        ListDetail(
            nothing = "Choose an entry.",
            list = { selected, open -> InboxList(model, selected, open) },
            detail = { id, _, close ->
                Loaded(items, model::retry) { all ->
                    val item = all.find { it.id == id }
                    if (item == null) Muted("This entry was moved or deleted.", Modifier.padding(16.dp))
                    else InboxPane(model, item, close)
                }
            },
        )
    }
    if (capturing) CaptureDialog({ capturing = false }, model::capture)
}

@Composable
private fun InboxList(model: InboxViewModel, selected: String?, open: (String) -> Unit) {
    val status by model.status.collectAsStateWithLifecycle()
    val items by model.items.collectAsStateWithLifecycle()
    Column {
        PrimaryTabRow(TABS.indexOfFirst { it.first == status }, containerColor = Color.Transparent) {
            for ((tab, label) in TABS) {
                Tab(tab == status, { model.filter(tab) }, text = { Text(label) })
            }
        }
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 88.dp)) {
            item {
                Loaded(items, model::retry) {
                    if (it.isEmpty()) Muted("Nothing here.", Modifier.padding(16.dp))
                }
            }
            items(items.valueOrNull.orEmpty(), InboxItem::id) { item ->
                val title = item.album?.title ?: item.content
                EntryRow(title, item.kind, item.id == selected) { open(item.id) }
            }
        }
    }
}

@Composable
private fun CaptureDialog(onDismiss: () -> Unit, onSubmit: (kind: String, content: String) -> Unit) {
    val kinds = listOf("note", "link", "artist", "release", "track")
    var kind by rememberSaveable { mutableStateOf(kinds.first()) }
    var content by rememberSaveable { mutableStateOf("") }
    val submit = {
        onDismiss()
        onSubmit(kind, content)
    }
    FormDialog("Add entry", "Add", onDismiss, submit, enabled = content.isNotBlank()) {
        Muted("Something to look at later, like a song you heard.")
        Wrapping {
            for (each in kinds) FilterChip(each == kind, { kind = each }, { Text(each) })
        }
        Field("Text", content, { content = it }, lines = 3)
    }
}
