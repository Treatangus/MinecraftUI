package dev.minecraftui.android

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context

/** 由窗口提供纯文本服务，JNI 不持有 Activity 或系统剪贴板。 */
internal interface TextClipboard {
    /** 返回可供粘贴的纯文本，无法访问时返回空值。 */
    fun readText(): String?
    /** 写入纯文本，只有成功后才允许编辑器删除剪切的选区。 */
    fun writeText(text: String): Boolean
}

/** 只在用户明确请求时传输纯文本。文件、URI 和富文本不会隐式转成字符串。 */
internal class SystemTextClipboard(context: Context) : TextClipboard {
    /** 当前 Android 上下文提供的剪贴板服务。 */
    private val service = context.getSystemService(ClipboardManager::class.java)

    /** 读取第一项的文本，剪贴板为空或访问受限时返回空值。 */
    override fun readText(): String? = try {
        service?.primaryClip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.text?.toString()
    } catch (_: RuntimeException) {
        null
    }

    /** 将纯文本设为主剪贴项，系统拒绝访问时返回失败。 */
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
