package dev.minecraftui.android

import android.text.InputType

/** 与核心编辑器交换 UTF-16 下标。文字在最后一列，保留其中的制表符和换行。 */
internal data class EditingState(
    val session: Long,
    val anchor: Int,
    val caret: Int,
    val startComposing: Int,
    val endComposing: Int,
    val flags: Int,
    val x: Float,
    val y: Float,
    val width: Float,
    val height: Float,
    val text: String,
) {
    val password get() = flags and 1 != 0

    /** 布局提示和密码保护分别生效。数字键盘允许的输入仍由 Rust 校验。 */
    fun inputType(multiline: Boolean): Int {
        if (flags and 2 != 0) {
            return InputType.TYPE_CLASS_NUMBER or
                (if (flags and 4 != 0) InputType.TYPE_NUMBER_FLAG_SIGNED else 0) or
                (if (flags and 8 != 0) InputType.TYPE_NUMBER_FLAG_DECIMAL else 0) or
                (if (password) InputType.TYPE_NUMBER_VARIATION_PASSWORD else 0)
        }
        return InputType.TYPE_CLASS_TEXT or
            (if (password) InputType.TYPE_TEXT_VARIATION_PASSWORD else 0) or
            (if (multiline) InputType.TYPE_TEXT_FLAG_MULTI_LINE else 0)
    }

    val start get() = minOf(anchor, caret)
    val end get() = maxOf(anchor, caret)

    companion object {
        fun read(handle: Long): EditingState? {
            val data = Native.textState(handle)?.split('\t', limit = 11) ?: return null
            if (data.size != 11) return null
            return EditingState(
                data[0].toLong(), data[1].toInt(), data[2].toInt(),
                data[3].toInt(), data[4].toInt(), data[5].toInt(),
                data[6].toFloat(), data[7].toFloat(), data[8].toFloat(), data[9].toFloat(), data[10],
            )
        }
    }
}
