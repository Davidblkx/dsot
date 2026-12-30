package pt.davidpires.dsot.data

import android.content.Context
import android.net.Uri
import androidx.documentfile.provider.DocumentFile
import java.io.File
import java.io.IOException

private val AUDIO = setOf(
    "aac", "aif", "aiff", "alac", "ape", "flac", "m4a", "m4b", "mp3", "mp4", "mpc", "oga", "ogg",
    "opus", "wav", "wv",
)

/** Rust needs files, but Android only shows documents of a folder that was picked. */
fun interface FolderCopier {
    /** Copy the audio files of a picked folder. Returns the new folder, or `null` without any. */
    fun copy(source: Uri): File?
}

class DocumentCopier(private val context: Context, private val target: File) : FolderCopier {
    override fun copy(source: Uri): File? {
        val folder = DocumentFile.fromTreeUri(context, source)
            ?: throw IOException("This folder cannot be read")
        val copy = unused(target, safeName(folder.name ?: "Music"))
        try {
            val count = copyAll(folder, copy)
            if (count == 0) copy.deleteRecursively()
            return copy.takeIf { count > 0 }
        } catch (e: IOException) {
            copy.deleteRecursively()
            throw e
        }
    }

    private fun copyAll(from: DocumentFile, to: File): Int = from.listFiles().sumOf { entry ->
        val target = to.resolve(safeName(entry.name ?: return@sumOf 0))
        when {
            entry.isDirectory -> copyAll(entry, target)
            target.extension.lowercase() in AUDIO -> {
                copyFile(entry.uri, target)
                1
            }
            else -> 0
        }
    }

    private fun copyFile(from: Uri, to: File) {
        to.parentFile?.mkdirs()
        val input = context.contentResolver.openInputStream(from)
            ?: throw IOException("${to.name} cannot be read")
        input.use { source -> to.outputStream().use(source::copyTo) }
    }
}

/** Names come from other apps, so they must not lead to another folder. */
internal fun safeName(name: String): String =
    name.replace(Regex("[/\\\\\\p{Cntrl}]"), "_").let { if (it.all { c -> c == '.' }) "_" else it }

private fun unused(parent: File, name: String): File =
    generateSequence(1) { it + 1 }
        .map { parent.resolve(if (it == 1) name else "$name ($it)") }
        .first { !it.exists() }

/** Remove folders without files, from the inside out, and [folder] itself. */
internal fun deleteEmptyFolders(folder: File) {
    // `delete` leaves folders that are not empty.
    folder.walkBottomUp().filter(File::isDirectory).forEach(File::delete)
}
