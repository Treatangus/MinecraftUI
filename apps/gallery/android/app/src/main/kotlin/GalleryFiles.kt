package dev.minecraftui.gallery

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import android.webkit.MimeTypeMap
import java.io.ByteArrayOutputStream
import java.util.Locale

/** 使用系统文档选择器，返回 URI 和文件元数据。 */
internal class GalleryFiles(
    private val activity: Activity,
    private val complete: (Long, Int, Array<String>, ByteArray?) -> Unit,
) {
    private data class Request(val id: Long, val maxBytes: Int)
    private var active: Request? = null

    @Suppress("DEPRECATION")
    fun open(id: Long, multiple: Boolean, accept: String, maxBytes: Int) {
        if (active != null) {
            complete(id, FAILED, emptyArray(), null)
            return
        }
        val patterns = accept.split(',').map { it.trim().lowercase(Locale.ROOT) }
            .filter { it.isNotEmpty() }
        val types = patterns.map { pattern ->
            if (pattern.startsWith('.')) {
                MimeTypeMap.getSingleton().getMimeTypeFromExtension(pattern.drop(1))
            } else {
                pattern.takeIf { '/' in it }
            }
        }
        val supported = types.filterNotNull().distinct()
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = if (types.contains(null)) "*/*" else supported.singleOrNull() ?: "*/*"
            if (types.none { it == null } && supported.size > 1 && "*/*" !in supported) {
                putExtra(Intent.EXTRA_MIME_TYPES, supported.toTypedArray())
            }
            putExtra(Intent.EXTRA_ALLOW_MULTIPLE, multiple)
        }
        active = Request(id, maxBytes)
        try {
            activity.startActivityForResult(intent, REQUEST)
        } catch (_: ActivityNotFoundException) {
            active = null
            complete(id, FAILED, emptyArray(), null)
        } catch (_: SecurityException) {
            active = null
            complete(id, FAILED, emptyArray(), null)
        }
    }

    fun receive(code: Int, result: Int, data: Intent?) {
        if (code != REQUEST) return
        val request = active ?: return
        val id = request.id
        active = null
        if (result != Activity.RESULT_OK || data == null) {
            complete(id, CANCELLED, emptyArray(), null)
            return
        }
        val uris = buildList<Uri> {
            val clip = data.clipData
            if (clip == null) data.data?.let(::add)
            else for (index in 0 until clip.itemCount) clip.getItemAt(index).uri?.let(::add)
        }.distinct()
        if (uris.isEmpty()) {
            complete(id, CANCELLED, emptyArray(), null)
            return
        }
        // 云端文档可能阻塞，在工作线程查询元数据和读取所需内容。
        Thread({
            val requiresBytes = request.maxBytes > 0
            val selected = if (requiresBytes) uris.take(1) else uris
            val selections = selected.flatMap(::describe).toTypedArray()
            val bytes = if (requiresBytes) read(selected.first(), request.maxBytes) else null
            val status = if (requiresBytes && bytes == null) FAILED else SELECTED
            activity.runOnUiThread {
                if (!activity.isDestroyed) complete(id, status, selections, bytes)
            }
        }, "minecraftui-file-metadata").start()
    }

    private fun read(uri: Uri, maxBytes: Int): ByteArray? = runCatching {
        activity.contentResolver.openInputStream(uri)?.use { input ->
            val buffer = ByteArray(8 * 1024)
            val output = ByteArrayOutputStream()
            while (true) {
                val count = input.read(buffer)
                if (count < 0) break
                if (count > maxBytes - output.size()) return null
                output.write(buffer, 0, count)
            }
            output.toByteArray()
        }
    }.getOrNull()

    private fun describe(uri: Uri): List<String> {
        val resolver = activity.contentResolver
        val columns = arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE)
        var name = uri.lastPathSegment?.substringAfterLast('/') ?: uri.toString()
        var size = ""
        runCatching {
            resolver.query(uri, columns, null, null, null)?.use { cursor ->
                if (cursor.moveToFirst()) {
                    val nameIndex = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    if (nameIndex >= 0) cursor.getString(nameIndex)?.let { name = it }
                    val sizeIndex = cursor.getColumnIndex(OpenableColumns.SIZE)
                    if (sizeIndex >= 0 && !cursor.isNull(sizeIndex)) {
                        size = cursor.getLong(sizeIndex).toString()
                    }
                }
            }
        }
        val mime = runCatching { resolver.getType(uri) }.getOrNull().orEmpty()
        return listOf(uri.toString(), name, size, mime)
    }

    private companion object {
        const val REQUEST = 410
        const val SELECTED = 0
        const val CANCELLED = 1
        const val FAILED = 2
    }
}
