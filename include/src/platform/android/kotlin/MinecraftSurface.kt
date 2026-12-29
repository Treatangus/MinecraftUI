package dev.minecraftui.android

import android.content.Context
import android.graphics.PixelFormat
import android.graphics.Rect
import android.os.SystemClock
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.accessibility.AccessibilityNodeProvider
import android.view.inputmethod.BaseInputConnection
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import android.view.inputmethod.InputMethodManager

/** 连接 Android 的 Surface 生命周期、输入系统与当前 Rust 窗口。 */
internal class MinecraftSurface(
    context: Context,
    savedState: String?,
    /** 将原生文件请求交给 Activity 启动系统选择器。 */
    private val openFiles: (Long, Boolean, String, Int) -> Unit,
    /** 新表面建立时传给原生窗口的交换链偏好。 */
    private val useSwapchain: Boolean,
) :
    SurfaceView(context), SurfaceHolder.Callback2 {
    /** 独立原生窗口的句柄，窗口关闭后归零。 */
    private var handle = Native.create(savedState).also {
        check(it != 0L) { "Failed to create MinecraftUI window" }
    }
    /** 是否已经收到当前表面的创建回调。 */
    private var hasSurface = false
    /** Activity 是否处于允许主动刷新和接收输入的前台状态。 */
    private var resumed = false
    /** 是否已向系统申请下一显示帧，防止重复排队。 */
    private var framePending = false
    /** 当前手势所属的稳定触点编号。 */
    private var activePointer = MotionEvent.INVALID_POINTER_ID
    /** 焦点控件是否正在使用文字输入服务。 */
    private var textInput = false
    /** 当前输入连接绑定的编辑会话编号，未编辑时为负数。 */
    private var inputSession = -1L
    /** 当前键盘布局、数值限制和密码保护的标志位。 */
    private var inputFlags = 0
    /** 输入法是否要求持续接收光标位置更新。 */
    private var monitorCursor = false
    /** 当前编辑器是否接收多行文字。 */
    private var textMultiline = false
    /** 由本窗口提供的系统纯文本剪贴板。 */
    private val clipboard = SystemTextClipboard(context)
    /** 负责建立输入连接、显示键盘及同步选区的系统服务。 */
    private val keyboard = context.getSystemService(InputMethodManager::class.java)
    /** 按物理像素保存的左、上、右、下四边安全距离。 */
    private val safeArea = Rect()
    /** 将原生语义快照暴露为可供系统操作的虚拟节点树。 */
    private val accessibility = Accessibility(
        this,
        snapshot = { Native.semanticNodes(handle) },
        perform = { id, action ->
            val handled = Native.semanticAction(handle, id, action, SystemClock.uptimeMillis())
            if (handled) {
                requestFocus()
                updateKeyboard(Native.acceptsText(handle), show = action == 0)
                playPendingSounds()
                startFilePicker()
                requestFrame()
            }
            handled
        },
    )
    /** 每个逻辑像素对应的物理像素数，随屏幕配置变化。 */
    private val density: Float
        get() = resources.displayMetrics.density

    /** 显示帧到达时清除排队标记并尝试提交画面。 */
    private val frame = Runnable {
        framePending = false
        drawFrame()
    }
    /** 延迟到期后重新申请下一显示帧。 */
    private val delayedFrame = Runnable { requestFrame() }
    /** 仅在窗口仍存活且已恢复时更新无障碍快照并请求绘制。 */
    private val invalidateUi = Runnable {
        if (handle != 0L && resumed) {
            accessibility.changed()
            requestFrame()
        }
    }
    /** 窗口强持有的唤醒回调，供仅保存弱引用的 JNI 从任意线程触发。 */
    private val reactiveFrame = Runnable {
        // JNI 可能从工作线程唤醒，只在主线程访问 View、无障碍快照和帧队列。
        if (android.os.Looper.myLooper() == android.os.Looper.getMainLooper()) {
            invalidateUi.run()
        } else {
            post(invalidateUi)
        }
    }

    /** 同步初始配置，登记原生帧唤醒器、输入焦点和表面回调。 */
    init {
        syncConfiguration()
        Native.setFrameWaker(handle, reactiveFrame)
        isFocusable = true
        isFocusableInTouchMode = true
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_YES
        holder.setFormat(PixelFormat.RGBA_8888)
        holder.addCallback(this)
    }

    /** 恢复原生窗口并请求刷新画面和无障碍节点。 */
    fun resume() {
        Native.resume(handle)
        resumed = true
        accessibility.changed()
        requestFrame()
    }

    /** 取消手势、输入法和未执行的帧回调，再暂停原生窗口。 */
    fun pause() {
        resumed = false
        cancelPointer()
        updateKeyboard(false)
        cancelFrame()
        accessibility.clear()
        Native.pause(handle)
    }

    /** 读取可供 Activity 重建时恢复的窗口状态。 */
    fun snapshot(): String? = Native.snapshot(handle)
    /** 按需读取窗口实际采用的渲染后端和提交统计。 */
    fun renderStatus(): String? = Native.renderStatus(handle)

    /** 配置变动时取消旧坐标系中的手势并重新布局。 */
    fun refreshViewport() {
        cancelPointer()
        syncConfiguration()
        accessibility.changed()
        requestFrame()
    }

    /** 接收物理像素边距，仅在安全区域变化时更新原生配置。 */
    fun setSafeArea(left: Int, top: Int, right: Int, bottom: Int) {
        if (safeArea.left == left && safeArea.top == top &&
            safeArea.right == right && safeArea.bottom == bottom
        ) return
        safeArea.set(left, top, right, bottom)
        syncInsets()
        accessibility.changed()
        requestFrame()
    }

    /** 将当前首选语言、系统字号倍率和安全边距交给原生窗口。 */
    private fun syncConfiguration() {
        val locales = resources.configuration.locales
        if (!locales.isEmpty) Native.setLocale(handle, locales[0].toLanguageTag())
        syncInsets()
    }

    /** 保留系统字号倍率，将四边安全距离换算为逻辑像素。 */
    private fun syncInsets() {
        val scale = density
        Native.configure(
            handle, resources.configuration.fontScale,
            safeArea.left / scale, safeArea.top / scale, safeArea.right / scale, safeArea.bottom / scale,
        )
    }

    /** 清理无障碍快照并通知原生窗口释放可重建资源。 */
    fun trimMemory() {
        accessibility.clear()
        if (handle != 0L) Native.trimMemory(handle)
    }

    /** 优先把返回操作交给焦点控件，更新键盘并报告是否消费。 */
    fun handleBack(): Boolean {
        val handled = sendKey(Native.KEY_ESCAPE)
        updateKeyboard(Native.acceptsText(handle))
        return handled
    }

    /** 仅向仍然存活的窗口回传选择结果并请求刷新。 */
    fun finishFilePicker(id: Long, status: Int, files: Array<String> = emptyArray(), bytes: ByteArray? = null) {
        if (handle == 0L) return
        Native.finishFilePicker(handle, id, status, files, bytes)
        requestFrame()
    }

    /** 解绑表面与唤醒回调，销毁原生窗口并使句柄失效。 */
    fun close() {
        pause()
        holder.removeCallback(this)
        Native.setFrameWaker(handle, null)
        removeCallbacks(invalidateUi)
        Native.destroy(handle)
        handle = 0
    }

    /** 通知原生窗口选择当前表面的提交方式并请求首帧。 */
    override fun surfaceCreated(holder: SurfaceHolder) {
        Native.surfaceChanged(handle, useSwapchain)
        hasSurface = true
        requestFrame()
    }

    /** 将系统给出的物理尺寸转换为逻辑尺寸，同步布局和语义节点。 */
    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        Native.resize(handle, width / density, height / density)
        accessibility.changed()
        requestFrame()
    }

    /** 停止帧调度，在系统销毁表面前归还原生窗口引用。 */
    override fun surfaceDestroyed(holder: SurfaceHolder) {
        // 先禁止新帧，再取消当前手势和待执行的绘制。
        hasSurface = false
        cancelPointer()
        cancelFrame()
        // 在系统回收 Surface 前释放交换链和原生窗口引用。
        if (handle != 0L) Native.surfaceChanged(handle, false)
    }

    /** 撤销排队的重绘并立即响应系统的同步重绘请求。 */
    override fun surfaceRedrawNeeded(holder: SurfaceHolder) {
        cancelFrame()
        drawFrame()
    }

    /** 处理重绘请求，确保即使绘制失败也通知系统回调完成。 */
    override fun surfaceRedrawNeededAsync(holder: SurfaceHolder, drawingFinished: Runnable) {
        try {
            surfaceRedrawNeeded(holder)
        } finally {
            drawingFinished.run()
        }
    }

    /** 失去窗口焦点时结束进行中的指针交互。 */
    override fun onWindowFocusChanged(hasWindowFocus: Boolean) {
        super.onWindowFocusChanged(hasWindowFocus)
        if (!hasWindowFocus) cancelPointer()
    }

    /** 向有效表面提交画面，并依据宿主返回的延迟安排下一帧。 */
    private fun drawFrame() {
        if (hasSurface && handle != 0L && holder.surface.isValid) {
            val delay = Native.render(handle, holder.surface, density, SystemClock.uptimeMillis())
            if (delay == -2L) android.util.Log.e("MinecraftUI", "Frame submission failed")
            accessibility.invalidateSnapshot()
            // 在状态回传或挂载期间发出的请求同样由当前窗口处理。
            if (resumed) startFilePicker()
            if (resumed && textInput) {
                updateKeyboard(Native.acceptsText(handle))
                syncSelection()
            }
            if (delay == 0L) requestFrame()
            if (delay > 0L && resumed && !framePending) {
                removeCallbacks(delayedFrame)
                postDelayed(delayedFrame, delay)
            }
        }
    }

    /** 合并来自输入、窗口状态和动画的请求，确保同一时间只排队一帧。 */
    private fun requestFrame() {
        removeCallbacks(delayedFrame)
        // 合并输入、状态更新和动画发来的请求，每次只等待一个显示帧。
        if (hasSurface && resumed && !framePending) {
            framePending = true
            postOnAnimation(frame)
        }
    }

    /** 移除显示帧和延迟唤醒两种回调。 */
    private fun cancelFrame() {
        removeCallbacks(frame)
        removeCallbacks(delayedFrame)
        framePending = false
    }

    /** 窗口处于前台时消费待播放的交互反馈音。 */
    private fun playPendingSounds() {
        if (resumed) Native.playPendingSounds(handle)
    }

    /** 取出一条原生文件请求，参数不完整时回传失败状态。 */
    private fun startFilePicker() {
        val request = Native.takeFilePickerRequest(handle)?.split('\n', limit = 4) ?: return
        val id = request.firstOrNull()?.toLongOrNull() ?: return
        if (request.size == 4) openFiles(id, request[1] == "1", request[3], request[2].toIntOrNull() ?: 0)
        else finishFilePicker(id, 2)
    }

    /** 派发逻辑坐标指针事件并消费由此产生的反馈音和文件请求。 */
    private fun dispatchPointer(
        action: Int, timeMs: Long, x: Float = 0f, y: Float = 0f, tool: Int = MotionEvent.TOOL_TYPE_MOUSE,
    ): Boolean {
        val changed = Native.pointer(handle, action, x, y, timeMs, tool)
        if (changed) requestFrame()
        playPendingSounds()
        if (action == Native.POINTER_UP) startFilePicker()
        return changed
    }

    /** 将指定触点的物理位置换算为逻辑坐标后发送给原生窗口。 */
    private fun dispatchPosition(action: Int, event: MotionEvent, index: Int) {
        // 系统提供物理像素，运行时布局以逻辑像素计算。
        dispatchPointer(
            action, event.eventTime, event.getX(index) / density, event.getY(index) / density,
            tool = event.getToolType(index),
        )
    }

    /** 按时间顺序分发历史触点及最新位置，每批最多请求一次重绘。 */
    private fun dispatchMoves(event: MotionEvent, index: Int) {
        val scale = density
        val tool = event.getToolType(index)
        var changed = false
        // 按采样顺序补齐批次中的触点，保留各触点的时间供惯性测速。
        for (sample in 0 until event.historySize) {
            val sampleChanged = Native.pointer(
                handle,
                Native.POINTER_MOVE,
                event.getHistoricalX(index, sample) / scale,
                event.getHistoricalY(index, sample) / scale,
                event.getHistoricalEventTime(sample),
                tool,
            )
            changed = changed || sampleChanged
        }
        val latestChanged = Native.pointer(
            handle,
            Native.POINTER_MOVE,
            event.getX(index) / scale,
            event.getY(index) / scale,
            event.eventTime,
            tool,
        )
        if (changed || latestChanged) requestFrame()
        playPendingSounds()
    }

    /** 清除当前触点并向原生场景发送取消事件。 */
    private fun cancelPointer(timeMs: Long = SystemClock.uptimeMillis()) {
        activePointer = MotionEvent.INVALID_POINTER_ID
        dispatchPointer(Native.POINTER_CANCEL, timeMs)
    }

    /** 跟踪开始手势的触点，抬起时处理键盘和无障碍状态。 */
    override fun onTouchEvent(event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                requestFocus()
                activePointer = event.getPointerId(event.actionIndex)
                dispatchPosition(Native.POINTER_DOWN, event, event.actionIndex)
            }
            MotionEvent.ACTION_MOVE -> {
                // 触点索引可能变化，拖动期间按稳定 ID 查找触点。
                val index = event.findPointerIndex(activePointer)
                if (index >= 0) dispatchMoves(event, index)
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> {
                if (event.getPointerId(event.actionIndex) == activePointer) {
                    if ((event.flags and MotionEvent.FLAG_CANCELED) != 0) {
                        cancelPointer(event.eventTime)
                        return true
                    }
                    dispatchPosition(Native.POINTER_UP, event, event.actionIndex)
                    activePointer = MotionEvent.INVALID_POINTER_ID
                    updateKeyboard(Native.acceptsText(handle), show = true)
                    accessibility.changed()
                    performClick()
                }
            }
            MotionEvent.ACTION_CANCEL -> cancelPointer(event.eventTime)
        }
        return true
    }

    /** 保留系统视图点击回调供辅助功能使用。 */
    override fun performClick(): Boolean = super.performClick()

    /** 提供当前窗口的虚拟无障碍节点。 */
    override fun getAccessibilityNodeProvider(): AccessibilityNodeProvider = accessibility

    /** 优先把悬停交给触摸探索服务，未处理时沿用视图分发。 */
    override fun dispatchHoverEvent(event: MotionEvent): Boolean =
        accessibility.explore(event) || super.dispatchHoverEvent(event)

    /** 没有活动手势时同步悬停位置，指针离开时取消悬停。 */
    override fun onHoverEvent(event: MotionEvent): Boolean {
        if (activePointer != MotionEvent.INVALID_POINTER_ID) return true
        return when (event.actionMasked) {
            MotionEvent.ACTION_HOVER_ENTER, MotionEvent.ACTION_HOVER_MOVE -> {
                dispatchPosition(Native.POINTER_MOVE, event, event.actionIndex)
                true
            }
            MotionEvent.ACTION_HOVER_EXIT -> {
                cancelPointer(event.eventTime)
                true
            }
            else -> super.onHoverEvent(event)
        }
    }

    /** 滚轮事件先更新命中位置，再按逻辑像素发送纵向增量。 */
    override fun onGenericMotionEvent(event: MotionEvent): Boolean {
        if (event.actionMasked == MotionEvent.ACTION_SCROLL) {
            dispatchPosition(Native.POINTER_MOVE, event, 0)
            val delta = 48f * event.getAxisValue(MotionEvent.AXIS_VSCROLL)
            if (delta != 0f) return dispatchPointer(Native.POINTER_SCROLL, event.eventTime, y = delta)
        }
        return super.onGenericMotionEvent(event)
    }

    /** 将键盘与手柄输入分派为编辑快捷键、文字输入或导航操作。 */
    override fun onKeyDown(keyCode: Int, event: KeyEvent): Boolean {
        if (keyCode == KeyEvent.KEYCODE_BUTTON_B) {
            return event.repeatCount > 0 || handleBack() || super.onKeyDown(keyCode, event)
        }
        if (textInput && !event.isAltPressed && (event.isCtrlPressed || event.isMetaPressed)) {
            val transfer = when (keyCode) {
                KeyEvent.KEYCODE_C -> Native.COPY
                KeyEvent.KEYCODE_X -> Native.CUT
                KeyEvent.KEYCODE_V -> Native.PASTE
                else -> null
            }
            if (transfer != null) return event.repeatCount > 0 || transferText(inputSession, transfer)
            val action = when (keyCode) {
                KeyEvent.KEYCODE_A -> Native.SELECT_ALL
                KeyEvent.KEYCODE_Z -> if (event.isShiftPressed) Native.REDO else Native.UNDO
                KeyEvent.KEYCODE_Y -> Native.REDO
                else -> null
            }
            if (action != null) return edit(inputSession, action)
        }
        if (Native.acceptsText(handle) && !event.isCtrlPressed && !event.isMetaPressed) {
            val character = event.unicodeChar
            if (character > 0 && !Character.isISOControl(character) && Character.isValidCodePoint(character)) {
                return insertText(String(Character.toChars(character)))
            }
        }
        val code = when (keyCode) {
            KeyEvent.KEYCODE_TAB -> if (event.isShiftPressed) Native.KEY_BACK_TAB else Native.KEY_TAB
            KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_NUMPAD_ENTER,
            KeyEvent.KEYCODE_DPAD_CENTER, KeyEvent.KEYCODE_BUTTON_A ->
                Native.KEY_ENTER
            KeyEvent.KEYCODE_SPACE -> Native.KEY_SPACE
            KeyEvent.KEYCODE_DPAD_LEFT -> Native.KEY_LEFT
            KeyEvent.KEYCODE_DPAD_RIGHT -> Native.KEY_RIGHT
            KeyEvent.KEYCODE_DPAD_UP -> Native.KEY_UP
            KeyEvent.KEYCODE_DPAD_DOWN -> Native.KEY_DOWN
            KeyEvent.KEYCODE_MOVE_HOME -> Native.KEY_HOME
            KeyEvent.KEYCODE_MOVE_END -> Native.KEY_END
            KeyEvent.KEYCODE_ESCAPE -> Native.KEY_ESCAPE
            KeyEvent.KEYCODE_DEL -> Native.KEY_BACKSPACE
            KeyEvent.KEYCODE_FORWARD_DEL -> Native.KEY_DELETE
            else -> return super.onKeyDown(keyCode, event)
        }
        if (textInput && event.isShiftPressed && code in Native.KEY_LEFT..Native.KEY_END) {
            return edit(inputSession, Native.EXTEND, code)
        }
        if (event.repeatCount == 0 || (code != Native.KEY_ENTER && code != Native.KEY_SPACE)) {
            sendKey(code)
            updateKeyboard(Native.acceptsText(handle))
        }
        return true
    }

    /** 告知输入法当前视图是否具备活动编辑器。 */
    override fun onCheckIsTextEditor(): Boolean = textInput

    /** 为活动编辑会话创建输入连接，设置选区、键盘布局和提交按钮。 */
    override fun onCreateInputConnection(outAttrs: EditorInfo): InputConnection? {
        if (!textInput) return null
        val state = EditingState.read(handle) ?: return null
        outAttrs.initialSelStart = state.anchor
        outAttrs.initialSelEnd = state.caret
        outAttrs.inputType = state.inputType(textMultiline)
        outAttrs.imeOptions = EditorInfo.IME_FLAG_NO_EXTRACT_UI or
            (if (textMultiline) EditorInfo.IME_ACTION_NONE else EditorInfo.IME_ACTION_DONE)
        return MinecraftInputConnection(state.session)
    }

    /** 在会话或键盘布局变化时重建输入连接，按需显示或隐藏软键盘。 */
    private fun updateKeyboard(editing: Boolean, show: Boolean = false) {
        val multiline = editing && Native.textMultiline(handle)
        val state = if (editing) EditingState.read(handle) else null
        val session = state?.session ?: -1L
        val flags = state?.flags ?: 0
        if (textInput != editing || textMultiline != multiline || inputSession != session || inputFlags != flags) {
            inputSession = session
            inputFlags = flags
            monitorCursor = false
            textInput = editing
            textMultiline = multiline
            keyboard?.restartInput(this)
            if (!editing) keyboard?.hideSoftInputFromWindow(windowToken, 0)
        }
        if (editing && show) keyboard?.showSoftInput(this, 0)
    }

    /** 仅向支持文字输入的焦点控件提交字符。 */
    private fun insertText(text: String): Boolean {
        if (!Native.acceptsText(handle)) return false
        if (Native.inputText(handle, text)) requestFrame()
        return true
    }

    /** 派发按键并处理随之产生的重绘、反馈音和文件请求。 */
    private fun sendKey(code: Int): Boolean {
        val handled = Native.key(handle, code, SystemClock.uptimeMillis())
        if (handled) {
            accessibility.changed()
            requestFrame()
        }
        playPendingSounds()
        startFilePicker()
        return handled
    }

    /** 将选区和预编辑范围同步给输入法，按需提供光标到屏幕的坐标变换。 */
    private fun syncSelection(forceCursor: Boolean = false) {
        if (!textInput || handle == 0L) return
        val state = EditingState.read(handle) ?: return
        keyboard?.updateSelection(this, state.anchor, state.caret, state.startComposing, state.endComposing)
        if ((monitorCursor || forceCursor) && state.height > 0f) {
            val location = IntArray(2)
            getLocationOnScreen(location)
            val matrix = android.graphics.Matrix()
            matrix.setScale(density, density)
            matrix.postTranslate(location[0].toFloat(), location[1].toFloat())
            val cursor = android.view.inputmethod.CursorAnchorInfo.Builder()
                .setMatrix(matrix)
                .setSelectionRange(state.anchor, state.caret)
                .setInsertionMarkerLocation(
                    state.x, state.y, state.y + state.height * 0.8f, state.y + state.height,
                    android.view.inputmethod.CursorAnchorInfo.FLAG_HAS_VISIBLE_REGION,
                )
                .build()
            keyboard?.updateCursorAnchorInfo(this, cursor)
        }
    }

    /** 输入连接换代后拒绝来自旧键盘的操作，剪切与粘贴复用 Rust 编辑器的撤销栈。 */
    private fun transferText(session: Long, action: Int): Boolean {
        if (handle == 0L || !textInput || session != inputSession || !hasWindowFocus()) return false
        if (!Native.clipboard(handle, session, action, clipboard)) return false
        if (action != Native.COPY) {
            accessibility.changed()
            syncSelection()
            requestFrame()
        }
        return true
    }

    /** 检查输入会话再执行编辑，正文或选区变化后同步系统状态。 */
    private fun edit(session: Long, action: Int, a: Int = 0, b: Int = 0, text: String = ""): Boolean {
        if (handle == 0L || !textInput || session != inputSession) return false
        if (Native.editText(handle, session, action, a, b, text)) {
            accessibility.changed()
            syncSelection()
            requestFrame()
        }
        return true
    }

    /** 将系统输入法操作映射到绑定会话的原生编辑命令。 */
    private inner class MinecraftInputConnection(
        /** 创建连接时的会话编号，焦点改变后旧连接不能操作新编辑器。 */
        private val session: Long,
    ) : BaseInputConnection(this@MinecraftSurface, true) {
        /** 仅读取仍与本输入连接匹配的编辑快照。 */
        private fun state(): EditingState? = EditingState.read(handle)?.takeIf { it.session == session }

        /** 更新输入法尚未确认的文字及其相对光标位置。 */
        override fun setComposingText(text: CharSequence?, newCursorPosition: Int): Boolean =
            edit(session, Native.PREEDIT, newCursorPosition, text = text?.toString().orEmpty())

        /** 确认输入法提交的文字并采用指定的相对光标位置。 */
        override fun commitText(text: CharSequence?, newCursorPosition: Int): Boolean =
            edit(session, Native.COMMIT, newCursorPosition, text = text?.toString().orEmpty())

        /** 确认现有预编辑文字并退出组词状态。 */
        override fun finishComposingText(): Boolean = edit(session, Native.FINISH_PREEDIT)

        /** 按 UTF-16 下标设置选区，保留反向选择的方向。 */
        override fun setSelection(start: Int, end: Int): Boolean =
            edit(session, Native.SET_SELECTION, start, end)

        /** 读取选区前的文本，避免从 UTF-16 代理对中间开始。 */
        override fun getTextBeforeCursor(length: Int, flags: Int): CharSequence {
            val state = state() ?: return ""
            var start = state.start - length.coerceIn(0, state.start)
            if (start < state.start && state.text[start].isLowSurrogate()) start++
            return state.text.substring(start, state.start)
        }

        /** 读取选区后的文本，避免在 UTF-16 代理对中间截断。 */
        override fun getTextAfterCursor(length: Int, flags: Int): CharSequence {
            val state = state() ?: return ""
            var end = state.end + length.coerceIn(0, state.text.length - state.end)
            if (end > state.end && state.text[end - 1].isHighSurrogate()) end--
            return state.text.substring(state.end, end)
        }

        /** 仅返回非空且不受密码保护的选区正文。 */
        override fun getSelectedText(flags: Int): CharSequence? {
            val state = state() ?: return null
            if (state.start == state.end || state.password) return null
            return state.text.substring(state.start, state.end)
        }

        /** 按 UTF-16 单元数删除选区两侧的内容。 */
        override fun deleteSurroundingText(beforeLength: Int, afterLength: Int): Boolean =
            edit(session, Native.DELETE_UTF16, beforeLength, afterLength)

        /** 按 Unicode 码点数删除选区两侧的内容。 */
        override fun deleteSurroundingTextInCodePoints(beforeLength: Int, afterLength: Int): Boolean =
            edit(session, Native.DELETE_CODE_POINTS, beforeLength, afterLength)

        /** 将系统编辑菜单操作转交窗口剪贴板与原生撤销栈。 */
        override fun performContextMenuAction(id: Int): Boolean = when (id) {
            android.R.id.selectAll -> edit(session, Native.SELECT_ALL)
            android.R.id.copy -> transferText(session, Native.COPY)
            android.R.id.cut -> transferText(session, Native.CUT)
            android.R.id.paste, android.R.id.pasteAsPlainText -> transferText(session, Native.PASTE)
            android.R.id.undo -> edit(session, Native.UNDO)
            android.R.id.redo -> edit(session, Native.REDO)
            else -> false
        }

        /** 按输入法请求开启连续光标跟踪或立即回传当前位置。 */
        override fun requestCursorUpdates(cursorUpdateMode: Int): Boolean {
            if (session != inputSession) return false
            monitorCursor = cursorUpdateMode and InputConnection.CURSOR_UPDATE_MONITOR != 0
            if (cursorUpdateMode and InputConnection.CURSOR_UPDATE_IMMEDIATE != 0) syncSelection(true)
            return true
        }

        /** 多行编辑器处理换行，完成按钮提交编辑并重新同步键盘状态。 */
        override fun performEditorAction(actionCode: Int): Boolean {
            if (session != inputSession || state() == null) return false
            if (textMultiline && actionCode == EditorInfo.IME_ACTION_NONE) {
                finishComposingText()
                return insertText("\n")
            }
            if (actionCode != EditorInfo.IME_ACTION_DONE) return super.performEditorAction(actionCode)
            if (!edit(session, Native.SUBMIT)) return false
            updateKeyboard(Native.acceptsText(handle))
            return true
        }
    }
}
