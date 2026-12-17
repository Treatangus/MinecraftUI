package dev.minecraftui.gallery

import android.view.Surface

internal object Native {
    init {
        // 库名与 Rust JNI 桥接 crate 生成的原生库一致。
        System.loadLibrary("minecraftui_gallery_android")
    }

    @JvmStatic external fun create(savedState: Long, hasSavedState: Boolean): Long
    @JvmStatic external fun destroy(handle: Long)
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
    @JvmStatic external fun pause(handle: Long)
    @JvmStatic external fun trimMemory(handle: Long)
    @JvmStatic external fun semanticNodes(handle: Long): Array<String>?
    @JvmStatic external fun semanticAction(handle: Long, id: Int, action: Int, timeMs: Long): Boolean
    @JvmStatic external fun snapshot(handle: Long): Long
    @JvmStatic external fun snapshotNavigation(handle: Long): String?
    @JvmStatic external fun restoreNavigation(handle: Long, state: String)
    @JvmStatic external fun resize(handle: Long, width: Float, height: Float)
    // 返回下次绘制前的毫秒数，-1 表示等待下一次外部更新。
    @JvmStatic external fun render(handle: Long, surface: Surface, density: Float, timeMs: Long): Long
    @JvmStatic external fun pointer(
        handle: Long, action: Int, x: Float, y: Float, timeMs: Long, touch: Boolean,
    ): Boolean
    @JvmStatic external fun key(handle: Long, code: Int, timeMs: Long): Boolean
    @JvmStatic external fun acceptsText(handle: Long): Boolean
    @JvmStatic external fun textMultiline(handle: Long): Boolean
    @JvmStatic external fun inputText(handle: Long, text: String): Boolean
    @JvmStatic external fun takeSound(handle: Long): Int
    @JvmStatic external fun takeFilePickerRequest(handle: Long): String?
    @JvmStatic external fun finishFilePicker(
        handle: Long,
        id: Long,
        status: Int,
        files: Array<String>,
        bytes: ByteArray?,
    )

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
