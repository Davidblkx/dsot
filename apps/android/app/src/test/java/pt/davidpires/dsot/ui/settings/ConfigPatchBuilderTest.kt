package pt.davidpires.dsot.ui.settings

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import org.junit.Assert.assertEquals
import org.junit.Test
import pt.davidpires.dsot.data.with

val CONFIG: JsonObject = Json.parseToJsonElement(
    """{
        "data_dir": "/data",
        "device": {"name": "Fold"},
        "log": {"level": "info", "file": null},
        "network": {"enabled": true, "relay_urls": [], "peer_priority": 50,
            "auto_sync_on_start": true, "auto_sync_interval_secs": 900, "auto_sync_debounce_secs": 10},
        "playback": {"queue_prune_min_duration_secs": 900, "queue_prune_min_tracks": 10,
            "queue_max_saved": 50},
        "musicbrainz": {"contact": "me@example.org"},
        "catalog": {"providers": ["deezer"], "discogs": {"enabled": true, "token": "***"}},
        "github": {"token": "***", "repo": "a/b", "default_labels": [], "base_url": null},
        "storage": {
            "cache_max_bytes": 10,
            "local": {"default": {"path": "/music", "priority": 0}},
            "s3": {"b2": {"bucket": "b", "prefix": "p", "secret_access_key": "[REDACTED]"}}
        }
    }""",
).jsonObject

class ConfigPatchBuilderTest {
    private fun patch(vararg changes: Pair<String, Any?>): JsonObject {
        val edited = changes.fold(CONFIG) { config, (path, value) ->
            val json = when (value) {
                null -> null
                is JsonObject -> value
                is JsonPrimitive -> value
                is Number -> JsonPrimitive(value)
                else -> JsonPrimitive(value.toString())
            }
            config.with(path.split('.'), json)
        }
        return ConfigPatchBuilder.build(CONFIG, edited)
    }

    private fun json(text: String) = Json.parseToJsonElement(text)

    @Test
    fun `nothing changed means an empty patch without any secret`() {
        assertEquals(JsonObject(emptyMap()), patch())
    }

    @Test
    fun `only what changed is sent`() {
        val patch = patch("device.name" to "Tab", "network.peer_priority" to 5)
        assertEquals(json("""{"device":{"name":"Tab"},"network":{"peer_priority":5}}"""), patch)
        assertEquals("changed back", JsonObject(emptyMap()), patch("device.name" to "Fold"))
    }

    @Test
    fun `automatic syncs are configured`() {
        val patch = patch(
            "network.auto_sync_interval_secs" to 0,
            "network.auto_sync_debounce_secs" to 5,
            "network.auto_sync_on_start" to JsonPrimitive(false),
        )
        val expected = """{"network":{"auto_sync_on_start":false,"auto_sync_interval_secs":0,
            "auto_sync_debounce_secs":5}}"""
        assertEquals(json(expected), patch)
    }

    @Test
    fun `queues are pruned as configured`() {
        val patch = patch(
            "playback.queue_prune_min_duration_secs" to checkNotNull(secondsOfMinutes("1,5")),
            "playback.queue_prune_min_tracks" to 10,
            "playback.queue_max_saved" to 0,
        )
        val expected = """{"playback":{"queue_prune_min_duration_secs":90,"queue_max_saved":0}}"""
        assertEquals(json(expected), patch)
        assertEquals("15", minutes("900"))
        assertEquals("1.67", minutes("100"))
        assertEquals(100L, secondsOfMinutes(minutes("100")))
        for (text in listOf("", "-1", "soon")) assertEquals(null, secondsOfMinutes(text))
    }

    @Test
    fun `mirroring is configured`() {
        val patch = patch(
            "storage.mirror_max_concurrent" to 2,
            "storage.mirror_max_bytes_per_sec" to checkNotNull(bytesPerSecond("1,5")),
            "storage.local.default.auto_mirror" to JsonPrimitive(true),
            "storage.s3.b2.auto_mirror" to JsonPrimitive(true),
        )
        val expected = """{"storage":{"mirror_max_concurrent":2,"mirror_max_bytes_per_sec":1500000,
            "local":{"default":{"auto_mirror":true}},"s3":{"b2":{"auto_mirror":true}}}}"""
        assertEquals(json(expected), patch)
    }

    @Test
    fun `speeds are typed in megabytes`() {
        assertEquals(listOf("0", "2.5", "10"), listOf("0", "2500000", "10000000").map(::megabytes))
        assertEquals(1L, bytesPerSecond("0.000001"))
        for (typed in listOf("", "-1", "fast", "1e99")) assertEquals(null, bytesPerSecond(typed))
    }

    @Test
    fun `hidden secrets are never sent, also next to a change`() {
        for (hidden in HIDDEN) {
            val patch = patch(
                "catalog.discogs.token" to hidden,
                "catalog.discogs.enabled" to "x",
                "github.token" to hidden,
                "storage.s3.b2.secret_access_key" to hidden,
                "storage.s3.b2.bucket" to "c",
            )
            val expected =
                """{"catalog":{"discogs":{"enabled":"x"}},"storage":{"s3":{"b2":{"bucket":"c"}}}}"""
            assertEquals(json(expected), patch)
        }
    }

    @Test
    fun `secrets are replaced and removed`() {
        val replaced = patch("catalog.discogs.token" to "new")
        assertEquals(json("""{"catalog":{"discogs":{"token":"new"}}}"""), replaced)
        val removed = json("""{"catalog":{"discogs":{"token":null}}}""")
        assertEquals(removed, patch("catalog.discogs.token" to ""))
        assertEquals(removed, patch("catalog.discogs.token" to JsonNull))
    }

    @Test
    fun `the token of GitHub is kept, replaced and removed`() {
        assertEquals(json("""{"github":{"repo":"c/d"}}"""), patch("github.repo" to "c/d"))
        assertEquals(json("""{"github":{"token":"new"}}"""), patch("github.token" to "new"))
        assertEquals(json("""{"github":{"token":null}}"""), patch("github.token" to ""))
    }

    @Test
    fun `empty text only removes settings that may be missing`() {
        val expected = """{"device":{"name":""},"musicbrainz":{"contact":null},
            "storage":{"s3":{"b2":{"prefix":null}}}}"""
        val patch =
            patch("device.name" to "", "musicbrainz.contact" to " ", "storage.s3.b2.prefix" to "")
        assertEquals(json(expected), patch)
        assertEquals("missing already", JsonObject(emptyMap()), patch("log.file" to ""))
    }

    @Test
    fun `volumes are added and removed`() {
        val volume = json("""{"path":"/usb"}""").jsonObject
        val patch = patch(
            "storage.local.usb" to volume,
            "storage.local.empty" to JsonObject(emptyMap()),
            "storage.s3.b2" to null,
        )
        val expected =
            """{"storage":{"local":{"usb":{"path":"/usb"},"empty":{}},"remove_s3":["b2"]}}"""
        assertEquals(json(expected), patch)
    }
}
