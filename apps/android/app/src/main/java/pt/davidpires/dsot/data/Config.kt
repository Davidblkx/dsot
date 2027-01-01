package pt.davidpires.dsot.data

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject

/** Answer of `getConfigJson` and `patchConfigJson`. */
data class ConfigView(
    val config: JsonObject,
    /** Settings that are ignored, and why. */
    val warnings: List<String>,
    val restartRequired: Boolean,
    /** Shared settings like `github.repo` that the environment has its own value for. */
    val overridden: List<String> = emptyList(),
) {
    companion object {
        fun parse(json: String): ConfigView {
            val view = Json.parseToJsonElement(json).jsonObject
            return ConfigView(
                config = view["config"] as JsonObject,
                warnings = (view["warnings"] as? JsonArray).orEmpty().map { warning(it.jsonObject) },
                restartRequired = view.flag("restart_required"),
                overridden = view.texts("env_overridden_keys"),
            )
        }

        private fun warning(warning: JsonObject): String {
            val key = warning.text("key")
            return when (warning.text("kind")) {
                "unknown_key" -> "$key is not a known setting."
                else -> "$key is ignored: ${warning.text("reason")}"
            }
        }
    }
}

/** The value at a path like `log.level`. */
fun JsonObject.at(vararg path: String): JsonElement? =
    path.fold(this as JsonElement?) { tree, name -> (tree as? JsonObject)?.get(name) }

fun JsonObject.text(vararg path: String): String =
    (at(*path) as? JsonPrimitive)?.contentOrNull.orEmpty()

fun JsonObject.flag(vararg path: String): Boolean =
    (at(*path) as? JsonPrimitive)?.booleanOrNull ?: false

fun JsonObject.texts(vararg path: String): List<String> =
    (at(*path) as? JsonArray).orEmpty().mapNotNull { (it as? JsonPrimitive)?.contentOrNull }

fun JsonObject.section(vararg path: String): JsonObject =
    at(*path) as? JsonObject ?: JsonObject(emptyMap())

/** A copy with another value at the path, or without it if the value is `null`. */
fun JsonObject.with(path: List<String>, value: JsonElement?): JsonObject {
    val name = path.first()
    val next = if (path.size == 1) value else section(name).with(path.drop(1), value)
    return JsonObject(if (next == null) this - name else this + (name to next))
}

fun JsonElement?.isNothing(): Boolean = this == null || this is JsonNull
