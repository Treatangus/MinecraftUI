package dev.minecraftui.android

import android.view.Surface

/** Android 窗口与 Rust 宿主之间的 JNI 接口及双方约定的事件编号。 */
internal object Native {
    /** 按可选快照创建窗口，返回零表示初始化失败。 */
    @JvmStatic external fun create(savedState: String?): Long
    /** 释放原生窗口和关联的渲染、音频及输入资源。 */
    @JvmStatic external fun destroy(handle: Long)
    /** 表面创建或销毁时释放旧的提交资源，并传递宿主的直呈偏好。 */
    @JvmStatic external fun surfaceChanged(handle: Long, useSwapchain: Boolean)
    /** 登记唤醒窗口帧的回调，传入空值时解除绑定。 */
    @JvmStatic external fun setFrameWaker(handle: Long, waker: Runnable?)
    /** 使用系统首选语言标签更新窗口本地化设置。 */
    @JvmStatic external fun setLocale(handle: Long, languageTag: String)
    /** 同步系统字号倍率以及按逻辑像素换算的四边安全距离。 */
    @JvmStatic external fun configure(
        handle: Long,
        fontScale: Float,
        left: Float,
        top: Float,
        right: Float,
        bottom: Float,
    )
    /** 恢复场景输入和主动重绘。 */
    @JvmStatic external fun resume(handle: Long)
    /** 取消交互并释放可重建的窗口资源。 */
    @JvmStatic external fun pause(handle: Long)
    /** 系统内存紧张时裁剪图像、字体和保留帧缓存。 */
    @JvmStatic external fun trimMemory(handle: Long)
    /** 获取当前窗口的语义节点快照供无障碍服务查询。 */
    @JvmStatic external fun semanticNodes(handle: Long): Array<String>?
    /** 按节点编号分发无障碍操作，返回控件是否处理。 */
    @JvmStatic external fun semanticAction(handle: Long, id: Int, action: Int, timeMs: Long): Boolean
    /** 取得可用于恢复当前窗口的序列化快照。 */
    @JvmStatic external fun snapshot(handle: Long): String?
    /** 查询实际绘制路径、提交帧数、设备和最近错误。 */
    @JvmStatic external fun renderStatus(handle: Long): String?
    /** 按逻辑宽高调整原生窗口布局。 */
    @JvmStatic external fun resize(handle: Long, width: Float, height: Float)
    /** 提交一帧并返回下次绘制前的毫秒数，-1 表示空闲，-2 表示本轮提交失败。 */
    @JvmStatic external fun render(handle: Long, surface: Surface, density: Float, timeMs: Long): Long
    /** 发送带时间戳的指针事件，返回界面是否需要重绘。 */
    @JvmStatic external fun pointer(
        handle: Long, action: Int, x: Float, y: Float, timeMs: Long, tool: Int,
    ): Boolean
    /** 按单调时钟分发键盘或手柄按键，返回是否已处理。 */
    @JvmStatic external fun key(handle: Long, code: Int, timeMs: Long): Boolean
    /** 焦点控件是否接受文字输入。 */
    @JvmStatic external fun acceptsText(handle: Long): Boolean
    /** 焦点编辑器是否支持换行。 */
    @JvmStatic external fun textMultiline(handle: Long): Boolean
    /** 读取输入会话、选区、预编辑范围、光标位置和正文。 */
    @JvmStatic external fun textState(handle: Long): String?
    /** 对指定输入会话执行编辑操作，返回内容或选择是否发生变化。 */
    @JvmStatic external fun editText(
        handle: Long, session: Long, operation: Int, first: Int, second: Int, text: String,
    ): Boolean
    /** 在指定输入会话执行复制、剪切或粘贴，返回操作是否成功。 */
    @JvmStatic external fun clipboard(handle: Long, session: Long, action: Int, service: TextClipboard): Boolean
    /** 向焦点编辑器插入已提交的文字。 */
    @JvmStatic external fun inputText(handle: Long, text: String): Boolean
    /** 按当前音量消费本轮交互产生的反馈音。 */
    @JvmStatic external fun playPendingSounds(handle: Long)
    /** 取走下一条文件选择请求，无待处理请求时返回空值。 */
    @JvmStatic external fun takeFilePickerRequest(handle: Long): String?
    /** 按请求编号回传选择状态、文件描述和可选文件内容。 */
    @JvmStatic external fun finishFilePicker(
        handle: Long,
        id: Long,
        status: Int,
        files: Array<String>,
        bytes: ByteArray?,
    )

    /** 复制选区到系统剪贴板。 */
    const val COPY = 0
    /** 剪贴板写入成功后删除选区。 */
    const val CUT = 1
    /** 从剪贴板粘贴纯文本。 */
    const val PASTE = 2

    /** 设置输入法尚未确认的预编辑文字。 */
    const val PREEDIT = 0
    /** 确认当前预编辑并结束组词。 */
    const val FINISH_PREEDIT = 1
    /** 取消当前预编辑。 */
    const val CANCEL_PREEDIT = 2
    /** 按 UTF-16 下标设置选区锚点与光标。 */
    const val SET_SELECTION = 3
    /** 按 UTF-16 单元数删除光标两侧文字。 */
    const val DELETE_UTF16 = 4
    /** 按 Unicode 码点数删除光标两侧文字。 */
    const val DELETE_CODE_POINTS = 5
    /** 选择全部可编辑文字。 */
    const val SELECT_ALL = 6
    /** 撤销最近一次编辑。 */
    const val UNDO = 7
    /** 重做上一次撤销的编辑。 */
    const val REDO = 8
    /** 沿指定导航方向扩展选区。 */
    const val EXTEND = 9
    /** 确认输入法提交的正文。 */
    const val COMMIT = 10
    /** 提交当前编辑会话。 */
    const val SUBMIT = 11

    /** 更新悬停或拖动位置。 */
    const val POINTER_MOVE = 0
    /** 开始一次按压。 */
    const val POINTER_DOWN = 1
    /** 释放当前按压。 */
    const val POINTER_UP = 2
    /** 取消当前指针交互。 */
    const val POINTER_CANCEL = 3
    /** 传递纵向滚轮增量。 */
    const val POINTER_SCROLL = 4

    /** 将焦点移至下一控件。 */
    const val KEY_TAB = 0
    /** 将焦点移至上一控件。 */
    const val KEY_BACK_TAB = 1
    /** 回车或手柄确认。 */
    const val KEY_ENTER = 2
    /** 空格键激活。 */
    const val KEY_SPACE = 3
    /** 向左导航。 */
    const val KEY_LEFT = 4
    /** 向右导航。 */
    const val KEY_RIGHT = 5
    /** 向上导航。 */
    const val KEY_UP = 6
    /** 向下导航。 */
    const val KEY_DOWN = 7
    /** 移动到起始位置。 */
    const val KEY_HOME = 8
    /** 移动到结束位置。 */
    const val KEY_END = 9
    /** 取消当前操作或返回。 */
    const val KEY_ESCAPE = 10
    /** 删除光标前的内容。 */
    const val KEY_BACKSPACE = 11
    /** 删除光标后的内容。 */
    const val KEY_DELETE = 12
}
