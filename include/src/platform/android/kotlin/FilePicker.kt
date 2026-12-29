package dev.minecraftui.android

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import android.webkit.MimeTypeMap
import java.io.ByteArrayOutputStream
import java.util.Locale

/** 使用系统文档选择器，返回 URI 和文件元数据。 */
internal class FilePicker(
    /** 负责启动系统选择器和接收结果的窗口。 */
    private val activity: Activity,
    /** 在主线程回传请求编号、状态、文件元数据和可选的字节内容。 */
    private val complete: (Long, Int, Array<String>, ByteArray?) -> Unit,
) {
    /** 等待系统选择结果的请求，仅保留回传所需的信息。 */
    private data class Request(
        /** 原生窗口分配的请求编号。 */
        val id: Long,
        /** 单文件读取上限，零表示只查询元数据。 */
        val maxBytes: Int
    )
    /** 当前窗口正在等待的请求，收到结果或启动失败后清空。 */
    private var active: Request? = null

    /** 按允许的扩展名或 MIME 类型启动系统选择器，拒绝同一窗口的并发请求。 */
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

    /** 匹配系统返回的请求码，去重 URI 并在后台读取所需内容。 */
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

    /** 读取完整文件，超过字节上限或无法打开时返回空值。 */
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

    /** 依次返回 URI、显示名、字节数和 MIME 类型，未知大小或类型用空串表示。 */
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

    /** 选择器的系统请求码及与原生窗口约定的结果编号。 */
    private companion object {
        /** 用于识别文档选择器回调的 Activity 请求码。 */
        const val REQUEST = 410
        /** 用户已选择文件且所需内容读取成功。 */
        const val SELECTED = 0
        /** 用户取消选择或未返回可用 URI。 */
        const val CANCELLED = 1
        /** 选择器无法启动、窗口已有请求或文件读取失败。 */
        const val FAILED = 2
    }
}
