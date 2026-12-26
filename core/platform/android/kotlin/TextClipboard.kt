package dev.minecraftui.android

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context

/** 由窗口提供纯文本服务，JNI 不持有 Activity 或系统剪贴板。 */
internal interface TextClipboard {
    fun readText(): String?
    fun writeText(text: String): Boolean
}

/** 只在用户明确请求时传输纯文本。文件、URI 和富文本不会隐式转成字符串。 */
internal class SystemTextClipboard(context: Context) : TextClipboard {
    private val service = context.getSystemService(ClipboardManager::class.java)

    override fun readText(): String? = try {
        service?.primaryClip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.text?.toString()
    } catch (_: RuntimeException) {
        null
    }

    override fun writeText(text: String): Boolean {
        val clipboard = service ?: return false
        return try {
            clipboard.setPrimaryClip(ClipData.newPlainText("", text))
            true
        } catch (_: RuntimeException) {
            false
        }
    }
}
