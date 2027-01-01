package pt.davidpires.dsot.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import pt.davidpires.dsot.data.flag
import pt.davidpires.dsot.data.section
import pt.davidpires.dsot.data.text
import pt.davidpires.dsot.data.texts
import pt.davidpires.dsot.ui.common.Badge
import pt.davidpires.dsot.ui.common.CheckRow
import pt.davidpires.dsot.ui.common.Field
import pt.davidpires.dsot.ui.common.Muted
import pt.davidpires.dsot.ui.common.Section
import pt.davidpires.dsot.ui.common.Wrapping
import pt.davidpires.dsot.ui.common.providerName

private val CATALOGS = listOf("deezer", "musicbrainz", "discogs")
private val MODES = mapOf("read_only" to "read-only", "managed" to "managed")
private val VOLUME_NAME = Regex("[a-zA-Z0-9][a-zA-Z0-9_-]*")
private const val LAYOUT = "{artist}/{album}/{disc}-{track:02} - {title}.{ext}"
private const val MAX_SECONDS = 604_800L
private const val PRIORITY_HINT = "Lower is tried first."

@Composable
fun NetworkSection(editor: Editor) {
    Section("Network") {
        editor.Toggle(
            "Connect to paired devices",
            "network",
            "enabled",
            hint = "Needed to pair, sync, and get files of other devices.",
        )
        if (editor.config.flag("network", "enabled")) AutoSync(editor)
        editor.Toggle(
            "Use relays",
            "network",
            "relay_enabled",
            hint = "Without them, devices only find each other in the same network.",
        )
        if (editor.config.flag("network", "relay_enabled")) {
            editor.ListSetting(
                "Own relays, one URL per line",
                '\n',
                "network",
                "relay_urls",
                placeholder = "The public relays of Iroh",
            )
        }
        editor.Number(
            "Priority of paired devices as a source of files",
            "network",
            "peer_priority",
            hint = PRIORITY_HINT,
        )
    }
}

@Composable
private fun AutoSync(editor: Editor) {
    Muted("DSOT syncs by itself only while the app is open.")
    editor.Toggle("Sync when DSOT starts", "network", "auto_sync_on_start")
    editor.Number(
        "Sync regularly, in seconds",
        "network",
        "auto_sync_interval_secs",
        max = MAX_SECONDS,
        hint = "900 is every 15 minutes, 0 is never.",
    )
    editor.Number(
        "Sync after changes, in seconds",
        "network",
        "auto_sync_debounce_secs",
        max = MAX_SECONDS,
        hint = "Waits until nothing changed for so long. 0 to not sync after changes.",
    )
}

/** Texts with a [separator] between them. */
@Composable
private fun Editor.ListSetting(
    label: String,
    separator: Char,
    vararg path: String,
    hint: String? = null,
    placeholder: String? = null,
) {
    val entries = { typed: String -> typed.split(separator).map(String::trim).filter(String::isNotEmpty) }
    // Kept as typed, as empty entries are not part of the setting.
    val saved = config.texts(*path)
    var text by rememberSaveable { mutableStateOf(saved.joinToString("$separator")) }
    if (entries(text) != saved) text = saved.joinToString("$separator")
    Field(
        label,
        text,
        {
            text = it
            model.set(entries(it), *path)
        },
        hint = hint,
        placeholder = placeholder,
        lines = if (separator == '\n') 2 else 1,
    )
}

@Composable
fun CatalogSection(editor: Editor, overridden: List<String>) {
    val chosen = editor.config.texts("catalog", "providers")
    val setChosen = { names: List<String> -> editor.model.set(names, "catalog", "providers") }
    Section("Catalogs") {
        SyncedNote(overridden, "catalog", "musicbrainz")
        Muted("Albums are looked up in this order until a catalog matches.")
        for ((index, name) in (chosen + (CATALOGS - chosen.toSet())).withIndex()) {
            val isUsed = name in chosen
            Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
                CheckRow(
                    providerName(name),
                    isUsed,
                    { setChosen(if (it) chosen + name else chosen - name) },
                    Modifier.weight(1f),
                )
                if (isUsed && index > 0) {
                    val up = (chosen - name).toMutableList().apply { add(index - 1, name) }
                    TextButton({ setChosen(up) }) { Text("Up") }
                }
            }
        }
        editor.Toggle("Deezer is allowed", "catalog", "deezer", "enabled")
        editor.Toggle("Discogs is allowed", "catalog", "discogs", "enabled")
        editor.Secret(
            "Discogs token",
            "catalog",
            "discogs",
            "token",
            hint = "A free personal access token from discogs.com/settings/developers. Only your " +
                "own paired devices get it.",
        )
        editor.TextSetting(
            "MusicBrainz contact",
            "musicbrainz",
            "contact",
            hint = "An email address or URL that is sent to MusicBrainz with every request.",
        )
    }
}

@Composable
fun GitHubSection(editor: Editor, overridden: List<String>) {
    Section("GitHub") {
        SyncedNote(overridden, "github")
        Muted(
            "“Report an issue” creates an issue in this repository. That needs a fine-grained " +
                "personal access token for it, with the permission Issues: Read and write.",
        )
        editor.Secret(
            "GitHub token",
            "github",
            "token",
            hint = "Create one at github.com/settings/personal-access-tokens. Only your own " +
                "paired devices get it.",
        )
        editor.TextSetting("Repository", "github", "repo", placeholder = "owner/repo")
        editor.ListSetting(
            "Labels of every issue",
            ',',
            "github",
            "default_labels",
            hint = "Separated by commas.",
        )
    }
}

@Composable
fun VolumesSection(editor: Editor, saved: JsonObject) {
    val local = editor.config.section("storage", "local")
    val s3 = editor.config.section("storage", "s3")
    for (name in local.keys) {
        VolumeSection(editor, "local", name, name !in saved.section("storage", "local")) {
            LocalVolume(editor, name)
        }
    }
    for (name in s3.keys) {
        VolumeSection(editor, "s3", name, name !in saved.section("storage", "s3")) {
            Bucket(editor, name)
        }
    }
    MirrorSettings(editor)
    Section("Add storage") {
        Muted(
            "Android only lets DSOT use folders of its own, like the one of the default volume. " +
                "Use Storage → Import folder for music that is somewhere else.",
        )
        AddRow(
            "Name",
            mapOf(
                "Add folder" to { editor.model.set(newFolder(local), "storage", "local", it) },
                "Add S3 bucket" to { editor.model.set(newBucket(), "storage", "s3", it) },
            ),
        ) { VOLUME_NAME.matches(it) && it !in local && it !in s3 }
    }
}

@Composable
private fun VolumeSection(
    editor: Editor,
    kind: String,
    name: String,
    isNew: Boolean,
    content: @Composable () -> Unit,
) {
    Section(name) {
        Wrapping {
            Badge(if (kind == "local") "folder" else "S3")
            if (isNew) Badge("new")
        }
        content()
        editor.Number("Priority", "storage", kind, name, "priority", hint = PRIORITY_HINT)
        editor.Choice("Mode", MODES, "storage", kind, name, "mode") {
            editor.model.setMode(kind, name, it)
        }
        editor.Toggle("Never write tags into these files", "storage", kind, name, "no_metadata")
        AutoMirrorToggle(editor, kind, name)
        TextButton({ editor.model.set(null, "storage", kind, name) }) { Text("Remove $name") }
    }
}

@Composable
private fun LocalVolume(editor: Editor, name: String) {
    editor.TextSetting("Folder", "storage", "local", name, "path")
    editor.TextSetting("Layout of new files", "storage", "local", name, "layout")
    editor.Toggle(
        "Offer these files to paired devices",
        "storage",
        "local",
        name,
        "advertise_to_peers",
    )
}

@Composable
private fun Bucket(editor: Editor, name: String) {
    editor.TextSetting("Bucket", "storage", "s3", name, "bucket")
    editor.TextSetting("Region", "storage", "s3", name, "region")
    editor.TextSetting("Endpoint", "storage", "s3", name, "endpoint", placeholder = "AWS")
    editor.TextSetting("Prefix", "storage", "s3", name, "prefix", placeholder = "None")
    editor.Secret("Access key id", "storage", "s3", name, "access_key_id")
    editor.Secret("Secret access key", "storage", "s3", name, "secret_access_key")
    editor.Toggle("Put the bucket in the path of URLs", "storage", "s3", name, "path_style")
}

private fun newFolder(existing: JsonObject) = buildJsonObject {
    put("path", "")
    put("priority", 10)
    put("mode", "read_only")
    put("layout", existing.text("default", "layout").ifEmpty { LAYOUT })
    put("advertise_to_peers", true)
    put("no_metadata", false)
    put("auto_mirror", false)
}

private fun newBucket() = buildJsonObject {
    put("endpoint", JsonNull)
    put("region", "us-east-1")
    put("bucket", "")
    put("prefix", JsonNull)
    put("priority", 100)
    put("mode", "managed")
    put("path_style", false)
    put("no_metadata", true)
    put("auto_mirror", false)
    put("access_key_id", JsonNull)
    put("secret_access_key", JsonNull)
}
