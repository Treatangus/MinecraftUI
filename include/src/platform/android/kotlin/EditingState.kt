package dev.minecraftui.android

import android.text.InputType

/** 与核心编辑器交换 UTF-16 下标。文字在最后一列，保留其中的制表符和换行。 */
internal data class EditingState(
    /** 输入连接对应的编辑会话编号，用于识别失效的键盘操作。 */
    val session: Long,
    /** 选区锚点的 UTF-16 下标，反向选择时可能大于光标下标。 */
    val anchor: Int,
    /** 当前光标的 UTF-16 下标。 */
    val caret: Int,
    /** 预编辑文本的起始下标，无预编辑时为负数。 */
    val startComposing: Int,
    /** 预编辑文本的结束下标，不包含该位置。 */
    val endComposing: Int,
    /** 密码、数值、符号和小数输入选项的位标志。 */
    val flags: Int,
    /** 光标左边缘相对窗口的逻辑横坐标。 */
    val x: Float,
    /** 光标上边缘相对窗口的逻辑纵坐标。 */
    val y: Float,
    /** 光标矩形的逻辑宽度。 */
    val width: Float,
    /** 光标矩形的逻辑高度。 */
    val height: Float,
    /** 编辑器向输入法提供的文本快照。 */
    val text: String,
) {
    /** 当前会话是否需要密码保护。 */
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

    /** 按文本顺序计算的选区起点。 */
    val start get() = minOf(anchor, caret)
    /** 按文本顺序计算的选区终点，不包含该位置。 */
    val end get() = maxOf(anchor, caret)

    /** 从原生窗口读取编辑快照的入口。 */
    companion object {
        /** 解析固定字段和末尾正文，窗口未编辑或字段不全时返回空值。 */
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
