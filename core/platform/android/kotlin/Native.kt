package dev.minecraftui.android

import android.view.Surface

internal object Native {
    @JvmStatic external fun create(savedState: String?): Long
    @JvmStatic external fun destroy(handle: Long)
    @JvmStatic external fun surfaceChanged(handle: Long, useSwapchain: Boolean)
    @JvmStatic external fun setFrameWaker(handle: Long, waker: Runnable?)
    @JvmStatic external fun setLocale(handle: Long, languageTag: String)
    @JvmStatic external fun configure(
        handle: Long,
        fontScale: Float,
        left: Float,
        top: Float,
        right: Float,
        bottom: Float,
    )
    @JvmStatic external fun resume(handle: Long)
    @JvmStatic external fun pause(handle: Long)
    @JvmStatic external fun trimMemory(handle: Long)
    @JvmStatic external fun semanticNodes(handle: Long): Array<String>?
    @JvmStatic external fun semanticAction(handle: Long, id: Int, action: Int, timeMs: Long): Boolean
    @JvmStatic external fun snapshot(handle: Long): String?
    @JvmStatic external fun renderStatus(handle: Long): String?
    @JvmStatic external fun resize(handle: Long, width: Float, height: Float)
    // 返回下次绘制前的毫秒数，-1 表示空闲，-2 表示本轮提交失败。
    @JvmStatic external fun render(handle: Long, surface: Surface, density: Float, timeMs: Long): Long
    @JvmStatic external fun pointer(
        handle: Long, action: Int, x: Float, y: Float, timeMs: Long, tool: Int,
    ): Boolean
    @JvmStatic external fun key(handle: Long, code: Int, timeMs: Long): Boolean
    @JvmStatic external fun acceptsText(handle: Long): Boolean
    @JvmStatic external fun textMultiline(handle: Long): Boolean
    @JvmStatic external fun textState(handle: Long): String?
    @JvmStatic external fun editText(
        handle: Long, session: Long, operation: Int, first: Int, second: Int, text: String,
    ): Boolean
    @JvmStatic external fun clipboard(handle: Long, session: Long, action: Int, service: TextClipboard): Boolean
    @JvmStatic external fun inputText(handle: Long, text: String): Boolean
    @JvmStatic external fun playPendingSounds(handle: Long)
    @JvmStatic external fun takeFilePickerRequest(handle: Long): String?
    @JvmStatic external fun finishFilePicker(
        handle: Long,
        id: Long,
        status: Int,
        files: Array<String>,
        bytes: ByteArray?,
    )

    const val COPY = 0
    const val CUT = 1
    const val PASTE = 2

    const val PREEDIT = 0
    const val FINISH_PREEDIT = 1
    const val CANCEL_PREEDIT = 2
    const val SET_SELECTION = 3
    const val DELETE_UTF16 = 4
    const val DELETE_CODE_POINTS = 5
    const val SELECT_ALL = 6
    const val UNDO = 7
    const val REDO = 8
    const val EXTEND = 9
    const val COMMIT = 10
    const val SUBMIT = 11

    const val POINTER_MOVE = 0
    const val POINTER_DOWN = 1
    const val POINTER_UP = 2
    const val POINTER_CANCEL = 3
    const val POINTER_SCROLL = 4

    const val KEY_TAB = 0
    const val KEY_BACK_TAB = 1
    const val KEY_ENTER = 2
    const val KEY_SPACE = 3
    const val KEY_LEFT = 4
    const val KEY_RIGHT = 5
    const val KEY_UP = 6
    const val KEY_DOWN = 7
    const val KEY_HOME = 8
    const val KEY_END = 9
    const val KEY_ESCAPE = 10
    const val KEY_BACKSPACE = 11
    const val KEY_DELETE = 12
}
