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

internal class MinecraftSurface(
    context: Context,
    savedState: String?,
    private val openFiles: (Long, Boolean, String, Int) -> Unit,
    private val useSwapchain: Boolean = false,
) :
    SurfaceView(context), SurfaceHolder.Callback2 {
    private var handle = Native.create(savedState).also {
        check(it != 0L) { "Failed to create MinecraftUI window" }
    }
    private var hasSurface = false
    private var resumed = false
    private var framePending = false
    private var activePointer = MotionEvent.INVALID_POINTER_ID
    private var textInput = false
    private var inputSession = -1L
    private var inputFlags = 0
    private var monitorCursor = false
    private var textMultiline = false
    private val clipboard = SystemTextClipboard(context)
    private val keyboard = context.getSystemService(InputMethodManager::class.java)
    private val safeArea = Rect()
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
    private val density: Float
        get() = resources.displayMetrics.density

    private val frame = Runnable {
        framePending = false
        drawFrame()
    }
    private val delayedFrame = Runnable { requestFrame() }
    // 保留 Runnable 的强引用，Rust 侧只持有 JNI 弱引用。
    private val invalidateUi = Runnable {
        if (handle != 0L && resumed) {
            accessibility.changed()
            requestFrame()
        }
    }
    private val reactiveFrame = Runnable {
        // JNI 可能从工作线程唤醒，只在主线程访问 View、无障碍快照和帧队列。
        if (android.os.Looper.myLooper() == android.os.Looper.getMainLooper()) {
            invalidateUi.run()
        } else {
            post(invalidateUi)
        }
    }

    init {
        syncConfiguration()
        Native.setFrameWaker(handle, reactiveFrame)
        isFocusable = true
        isFocusableInTouchMode = true
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_YES
        holder.setFormat(PixelFormat.RGBA_8888)
        holder.addCallback(this)
    }

    fun resume() {
        Native.resume(handle)
        resumed = true
        accessibility.changed()
        requestFrame()
    }

    fun pause() {
        resumed = false
        cancelPointer()
        updateKeyboard(false)
        cancelFrame()
        accessibility.clear()
        Native.pause(handle)
    }

    fun snapshot(): String? = Native.snapshot(handle)
    fun renderStatus(): String? = Native.renderStatus(handle)

    fun refreshViewport() {
        cancelPointer()
        syncConfiguration()
        accessibility.changed()
        requestFrame()
    }

    fun setSafeArea(left: Int, top: Int, right: Int, bottom: Int) {
        if (safeArea.left == left && safeArea.top == top &&
            safeArea.right == right && safeArea.bottom == bottom
        ) return
        safeArea.set(left, top, right, bottom)
        syncInsets()
        accessibility.changed()
        requestFrame()
    }

    private fun syncConfiguration() {
        val locales = resources.configuration.locales
        if (!locales.isEmpty) Native.setLocale(handle, locales[0].toLanguageTag())
        syncInsets()
    }

    private fun syncInsets() {
        val scale = density
        Native.configure(
            handle, resources.configuration.fontScale,
            safeArea.left / scale, safeArea.top / scale, safeArea.right / scale, safeArea.bottom / scale,
        )
    }

    fun trimMemory() {
        accessibility.clear()
        if (handle != 0L) Native.trimMemory(handle)
    }

    fun handleBack(): Boolean {
        val handled = sendKey(Native.KEY_ESCAPE)
        updateKeyboard(Native.acceptsText(handle))
        return handled
    }

    fun finishFilePicker(id: Long, status: Int, files: Array<String> = emptyArray(), bytes: ByteArray? = null) {
        if (handle == 0L) return
        Native.finishFilePicker(handle, id, status, files, bytes)
        requestFrame()
    }

    fun close() {
        pause()
        holder.removeCallback(this)
        Native.setFrameWaker(handle, null)
        removeCallbacks(invalidateUi)
        Native.destroy(handle)
        handle = 0
    }

    override fun surfaceCreated(holder: SurfaceHolder) {
        Native.surfaceChanged(handle, useSwapchain)
        hasSurface = true
        requestFrame()
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        Native.resize(handle, width / density, height / density)
        accessibility.changed()
        requestFrame()
    }

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        // 先禁止新帧，再取消当前手势和待执行的绘制。
        hasSurface = false
        cancelPointer()
        cancelFrame()
        // 在系统回收 Surface 前释放交换链和原生窗口引用。
        if (handle != 0L) Native.surfaceChanged(handle, false)
    }

    override fun surfaceRedrawNeeded(holder: SurfaceHolder) {
        cancelFrame()
        drawFrame()
    }

    override fun surfaceRedrawNeededAsync(holder: SurfaceHolder, drawingFinished: Runnable) {
        try {
            surfaceRedrawNeeded(holder)
        } finally {
            drawingFinished.run()
        }
    }

    override fun onWindowFocusChanged(hasWindowFocus: Boolean) {
        super.onWindowFocusChanged(hasWindowFocus)
        if (!hasWindowFocus) cancelPointer()
    }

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

    private fun requestFrame() {
        removeCallbacks(delayedFrame)
        // 合并输入、状态更新和动画发来的请求，每次只等待一个显示帧。
        if (hasSurface && resumed && !framePending) {
            framePending = true
            postOnAnimation(frame)
        }
    }

    private fun cancelFrame() {
        removeCallbacks(frame)
        removeCallbacks(delayedFrame)
        framePending = false
    }

    private fun playPendingSounds() {
        if (resumed) Native.playPendingSounds(handle)
    }

    private fun startFilePicker() {
        val request = Native.takeFilePickerRequest(handle)?.split('\n', limit = 4) ?: return
        val id = request.firstOrNull()?.toLongOrNull() ?: return
        if (request.size == 4) openFiles(id, request[1] == "1", request[3], request[2].toIntOrNull() ?: 0)
        else finishFilePicker(id, 2)
    }

    private fun dispatchPointer(
        action: Int, timeMs: Long, x: Float = 0f, y: Float = 0f, tool: Int = MotionEvent.TOOL_TYPE_MOUSE,
    ): Boolean {
        val changed = Native.pointer(handle, action, x, y, timeMs, tool)
        if (changed) requestFrame()
        playPendingSounds()
        if (action == Native.POINTER_UP) startFilePicker()
        return changed
    }

    private fun dispatchPosition(action: Int, event: MotionEvent, index: Int) {
        // 系统提供物理像素，运行时布局以逻辑像素计算。
        dispatchPointer(
            action, event.eventTime, event.getX(index) / density, event.getY(index) / density,
            tool = event.getToolType(index),
        )
    }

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

    private fun cancelPointer(timeMs: Long = SystemClock.uptimeMillis()) {
        activePointer = MotionEvent.INVALID_POINTER_ID
        dispatchPointer(Native.POINTER_CANCEL, timeMs)
    }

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

    override fun performClick(): Boolean = super.performClick()

    override fun getAccessibilityNodeProvider(): AccessibilityNodeProvider = accessibility

    override fun dispatchHoverEvent(event: MotionEvent): Boolean =
        accessibility.explore(event) || super.dispatchHoverEvent(event)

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

    override fun onGenericMotionEvent(event: MotionEvent): Boolean {
        if (event.actionMasked == MotionEvent.ACTION_SCROLL) {
            dispatchPosition(Native.POINTER_MOVE, event, 0)
            val delta = 48f * event.getAxisValue(MotionEvent.AXIS_VSCROLL)
            if (delta != 0f) return dispatchPointer(Native.POINTER_SCROLL, event.eventTime, y = delta)
        }
        return super.onGenericMotionEvent(event)
    }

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

    override fun onCheckIsTextEditor(): Boolean = textInput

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

    private fun insertText(text: String): Boolean {
        if (!Native.acceptsText(handle)) return false
        if (Native.inputText(handle, text)) requestFrame()
        return true
    }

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

    private fun edit(session: Long, action: Int, a: Int = 0, b: Int = 0, text: String = ""): Boolean {
        if (handle == 0L || !textInput || session != inputSession) return false
        if (Native.editText(handle, session, action, a, b, text)) {
            accessibility.changed()
            syncSelection()
            requestFrame()
        }
        return true
    }

    private inner class MinecraftInputConnection(
        private val session: Long,
    ) : BaseInputConnection(this@MinecraftSurface, true) {
        private fun state(): EditingState? = EditingState.read(handle)?.takeIf { it.session == session }

        override fun setComposingText(text: CharSequence?, newCursorPosition: Int): Boolean =
            edit(session, Native.PREEDIT, newCursorPosition, text = text?.toString().orEmpty())

        override fun commitText(text: CharSequence?, newCursorPosition: Int): Boolean =
            edit(session, Native.COMMIT, newCursorPosition, text = text?.toString().orEmpty())

        override fun finishComposingText(): Boolean = edit(session, Native.FINISH_PREEDIT)

        override fun setSelection(start: Int, end: Int): Boolean =
            edit(session, Native.SET_SELECTION, start, end)

        override fun getTextBeforeCursor(length: Int, flags: Int): CharSequence {
            val state = state() ?: return ""
            var start = state.start - length.coerceIn(0, state.start)
            if (start < state.start && state.text[start].isLowSurrogate()) start++
            return state.text.substring(start, state.start)
        }

        override fun getTextAfterCursor(length: Int, flags: Int): CharSequence {
            val state = state() ?: return ""
            var end = state.end + length.coerceIn(0, state.text.length - state.end)
            if (end > state.end && state.text[end - 1].isHighSurrogate()) end--
            return state.text.substring(state.end, end)
        }

        override fun getSelectedText(flags: Int): CharSequence? {
            val state = state() ?: return null
            if (state.start == state.end || state.password) return null
            return state.text.substring(state.start, state.end)
        }

        override fun deleteSurroundingText(beforeLength: Int, afterLength: Int): Boolean =
            edit(session, Native.DELETE_UTF16, beforeLength, afterLength)

        override fun deleteSurroundingTextInCodePoints(beforeLength: Int, afterLength: Int): Boolean =
            edit(session, Native.DELETE_CODE_POINTS, beforeLength, afterLength)

        override fun performContextMenuAction(id: Int): Boolean = when (id) {
            android.R.id.selectAll -> edit(session, Native.SELECT_ALL)
            android.R.id.copy -> transferText(session, Native.COPY)
            android.R.id.cut -> transferText(session, Native.CUT)
            android.R.id.paste, android.R.id.pasteAsPlainText -> transferText(session, Native.PASTE)
            android.R.id.undo -> edit(session, Native.UNDO)
            android.R.id.redo -> edit(session, Native.REDO)
            else -> false
        }

        override fun requestCursorUpdates(cursorUpdateMode: Int): Boolean {
            if (session != inputSession) return false
            monitorCursor = cursorUpdateMode and InputConnection.CURSOR_UPDATE_MONITOR != 0
            if (cursorUpdateMode and InputConnection.CURSOR_UPDATE_IMMEDIATE != 0) syncSelection(true)
            return true
        }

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
