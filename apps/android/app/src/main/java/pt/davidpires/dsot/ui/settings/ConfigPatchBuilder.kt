package pt.davidpires.dsot.ui.settings

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import pt.davidpires.dsot.data.section

/** What DSOT shows instead of a secret. */
val HIDDEN = setOf("***", "[REDACTED]")

/**
 * The smallest patch from one configuration to another, like `apps/web/src/lib/config/patch.ts`.
 * Settings that were not touched stay as they are in the file, and hidden secrets are never sent.
 */
object ConfigPatchBuilder {
    /** Settings that may be missing: empty text removes them. */
    private val OPTIONAL = setOf(
        "log.file",
        "musicbrainz.contact",
        "musicbrainz.base_url",
        "catalog.deezer.base_url",
        "catalog.discogs.base_url",
        "catalog.discogs.token",
        "github.token",
        "github.base_url",
    )
    private val OPTIONAL_S3 = setOf("endpoint", "prefix", "access_key_id", "secret_access_key")

    fun build(before: JsonObject, after: JsonObject): JsonObject {
        val patch = changes(before - "storage", after - "storage", OPTIONAL)
        val storage = storageChanges(before.section("storage"), after.section("storage"))
        return JsonObject(if (storage.isEmpty()) patch else patch + ("storage" to storage))
    }

    private fun changes(
        before: Map<String, JsonElement>,
        after: Map<String, JsonElement>,
        optional: Set<String>,
        at: String = "",
    ): JsonObject = JsonObject(
        buildMap {
            for ((name, value) in after) {
                val old = before[name]
                val path = at + name
                if (value is JsonObject) {
                    val inner = changes(old as? JsonObject ?: emptyMap(), value, optional, "$path.")
                    if (inner.isNotEmpty()) put(name, inner)
                    continue
                }
                if (isHidden(value)) continue
                val next = if (path in optional && isBlank(value)) JsonNull else value
                if (next != (old ?: JsonNull)) put(name, next)
            }
        },
    )

    private fun storageChanges(before: JsonObject, after: JsonObject): JsonObject {
        val volumes = setOf("local", "s3")
        val patch = changes(before - volumes, after - volumes, emptySet()).toMutableMap<String, JsonElement>()
        for ((kind, optional) in listOf("local" to emptySet(), "s3" to OPTIONAL_S3)) {
            val old = before.section(kind)
            val new = after.section(kind)
            val changed = new.mapValues { (name, volume) ->
                changes(old.section(name), volume as JsonObject, optional)
            }.filter { (name, change) -> name !in old || change.isNotEmpty() }
            if (changed.isNotEmpty()) patch[kind] = JsonObject(changed)
            val removed = (old.keys - new.keys).map(::JsonPrimitive)
            if (removed.isNotEmpty()) patch["remove_$kind"] = JsonArray(removed)
        }
        return JsonObject(patch)
    }

    private fun isBlank(value: JsonElement) =
        value is JsonPrimitive && value.isString && value.content.isBlank()

    fun isHidden(value: JsonElement?): Boolean = value is JsonPrimitive && value.content in HIDDEN
}
