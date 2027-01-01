package pt.davidpires.dsot.ui.library

import pt.davidpires.dsot.ffi.AlbumSummary
import pt.davidpires.dsot.ffi.Artist
import pt.davidpires.dsot.ffi.Composer
import pt.davidpires.dsot.ffi.Release
import pt.davidpires.dsot.ui.common.plural

/** What the library can show: a kind and an id as one text, which survives rotating. */
enum class LibraryKind {
    Artist, Album, Release, Composer, Playlist;

    fun key(id: String) = "$name:$id"
}

fun parseKey(key: String): Pair<LibraryKind, String>? {
    val kind = LibraryKind.entries.find { it.name == key.substringBefore(':') } ?: return null
    return kind to key.substringAfter(':', "")
}

/** Opens the default or only edition of an album, or else all of them to choose from. */
val AlbumSummary.key: String
    get() = albumKey(id, effectiveReleaseId)

fun albumKey(albumId: String, effectiveReleaseId: String?): String =
    effectiveReleaseId?.let(LibraryKind.Release::key) ?: LibraryKind.Album.key(albumId)

/** The types of albums, and how people call them. */
val ALBUM_TYPES = mapOf(
    "album" to "Studio album",
    "live" to "Live album",
    "ep" to "EP",
    "single" to "Single",
    "compilation" to "Compilation",
    "soundtrack" to "Soundtrack",
    "broadcast" to "Broadcast",
    "other" to "Other",
    "unknown" to "Unknown",
)

fun typeName(type: String): String = ALBUM_TYPES[type] ?: type

/** Studio albums are what one expects, so nothing is said about them. */
fun notableType(type: String): String? = typeName(type).takeIf { type != "album" && type != "unknown" }

/** Like "Low · 2002 · Live album · 3 editions". */
fun AlbumSummary.about(withArtist: Boolean = true): String? = listOfNotNull(
    artistName.ifEmpty { "Unknown artist" }.takeIf { withArtist },
    effectiveYear?.toString(),
    notableType(primaryType),
    plural(releaseCount, "edition").takeIf { releaseCount > 1u },
).joinToString(" · ").ifEmpty { null }

/** Tells an edition apart from the others of its album. */
val Release.editionName: String
    get() = listOfNotNull(releaseDate?.take(4), country, format).joinToString(" · ").ifEmpty { title }

enum class AlbumOrder(val label: String) {
    Title("Title"),
    Year("Year"),
    Recent("Recently added");

    /** Ids are in the order in which entries were created. Albums without a year are last. */
    fun sort(albums: List<AlbumSummary>): List<AlbumSummary> = when (this) {
        Title -> albums.sortedBy { it.title.lowercase() }
        Year -> albums.sortedWith(
            compareBy({ it.effectiveYear ?: Int.MAX_VALUE }, { it.title.lowercase() }),
        )
        Recent -> albums.sortedByDescending { it.id }
    }
}
