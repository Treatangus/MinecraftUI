package dev.minecraftui.gallery

import android.content.Context
import android.graphics.PixelFormat
import android.graphics.Rect
import android.os.SystemClock
import android.text.InputType
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.accessibility.AccessibilityNodeProvider
import android.view.inputmethod.BaseInputConnection
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import android.view.inputmethod.InputMethodManager

internal class GallerySurface(
    context: Context,
    savedState: Long?,
    private val openFiles: (Long, Boolean, String, Int) -> Unit,
) :
    SurfaceView(context), SurfaceHolder.Callback2 {
    private var handle = Native.create(savedState ?: 0L, savedState != null)
    private val sounds = GallerySounds(context)
    private var hasSurface = false
    private var resumed = false
    private var framePending = false
    private var activePointer = MotionEvent.INVALID_POINTER_ID
    private var textInput = false
    private var textMultiline = false
    private val keyboard = context.getSystemService(InputMethodManager::class.java)
    private val safeArea = Rect()
    private val accessibility = GalleryAccessibility(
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
    private val reactiveFrame = Runnable {
        accessibility.changed()
        requestFrame()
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
        sounds.pause()
        Native.pause(handle)
    }

    fun snapshot(): Long = Native.snapshot(handle)

    fun snapshotNavigation(): String? = Native.snapshotNavigation(handle)

    fun restoreNavigation(state: String) {
        Native.restoreNavigation(handle, state)
    }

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
        sounds.close()
        Native.setFrameWaker(handle, null)
        Native.destroy(handle)
        handle = 0
    }

    override fun surfaceCreated(holder: SurfaceHolder) {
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
            accessibility.invalidateSnapshot()
            if (resumed && textInput && !Native.acceptsText(handle)) updateKeyboard(false)
            playPendingSounds()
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
        while (resumed) {
            val request = Native.takeSound(handle)
            if (request == 0) return
            sounds.play(request)
        }
    }

    private fun startFilePicker() {
        val request = Native.takeFilePickerRequest(handle)?.split('\n', limit = 4) ?: return
        val id = request.firstOrNull()?.toLongOrNull() ?: return
        if (request.size == 4) openFiles(id, request[1] == "1", request[3], request[2].toIntOrNull() ?: 0)
        else finishFilePicker(id, 2)
    }

    private fun dispatchPointer(
        action: Int, timeMs: Long, x: Float = 0f, y: Float = 0f, touch: Boolean = false,
    ): Boolean {
        val changed = Native.pointer(handle, action, x, y, timeMs, touch)
        if (changed) requestFrame()
        playPendingSounds()
        if (action == Native.POINTER_UP) startFilePicker()
        return changed
    }

    private fun dispatchPosition(action: Int, event: MotionEvent, index: Int) {
        // 系统提供物理像素，运行时布局以逻辑像素计算。
        dispatchPointer(
            action, event.eventTime, event.getX(index) / density, event.getY(index) / density,
            touch = event.getToolType(index) == MotionEvent.TOOL_TYPE_FINGER,
        )
    }

    private fun dispatchMoves(event: MotionEvent, index: Int) {
        val scale = density
        val touch = event.getToolType(index) == MotionEvent.TOOL_TYPE_FINGER
        var changed = false
        // 按采样顺序补齐批次中的触点，保留各触点的时间供惯性测速。
        for (sample in 0 until event.historySize) {
            val sampleChanged = Native.pointer(
                handle,
                Native.POINTER_MOVE,
                event.getHistoricalX(index, sample) / scale,
                event.getHistoricalY(index, sample) / scale,
                event.getHistoricalEventTime(sample),
                touch,
            )
            changed = changed || sampleChanged
        }
        val latestChanged = Native.pointer(
            handle,
            Native.POINTER_MOVE,
            event.getX(index) / scale,
            event.getY(index) / scale,
            event.eventTime,
            touch,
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
        if (event.repeatCount == 0 || (code != Native.KEY_ENTER && code != Native.KEY_SPACE)) {
            sendKey(code)
            updateKeyboard(Native.acceptsText(handle))
        }
        return true
    }

    override fun onCheckIsTextEditor(): Boolean = textInput

    override fun onCreateInputConnection(outAttrs: EditorInfo): InputConnection? {
        if (!textInput) return null
        outAttrs.inputType = InputType.TYPE_CLASS_TEXT or
            (if (textMultiline) InputType.TYPE_TEXT_FLAG_MULTI_LINE else 0)
        outAttrs.imeOptions = EditorInfo.IME_FLAG_NO_EXTRACT_UI or
            (if (textMultiline) EditorInfo.IME_ACTION_NONE else EditorInfo.IME_ACTION_DONE)
        return GalleryInputConnection()
    }

    private fun updateKeyboard(editing: Boolean, show: Boolean = false) {
        val multiline = editing && Native.textMultiline(handle)
        if (textInput != editing || textMultiline != multiline) {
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

    private inner class GalleryInputConnection : BaseInputConnection(this@GallerySurface, true) {
        private var composing = ""

        // 候选串留在输入法中，Rust 只接收最终提交的文本。
        override fun setComposingText(text: CharSequence?, newCursorPosition: Int): Boolean {
            composing = text?.toString().orEmpty()
            return true
        }

        override fun commitText(text: CharSequence?, newCursorPosition: Int): Boolean {
            composing = ""
            return insertText(text?.toString().orEmpty())
        }

        override fun finishComposingText(): Boolean {
            val text = composing
            composing = ""
            if (text.isNotEmpty()) insertText(text)
            return true
        }

        override fun deleteSurroundingText(beforeLength: Int, afterLength: Int): Boolean {
            if (composing.isNotEmpty()) {
                val count = composing.codePointCount(0, composing.length)
                val end = composing.offsetByCodePoints(0, count - beforeLength.coerceIn(0, count))
                composing = composing.substring(0, end)
                return true
            }
            repeat(beforeLength.coerceIn(0, 32)) { sendKey(Native.KEY_BACKSPACE) }
            repeat(afterLength.coerceIn(0, 32)) { sendKey(Native.KEY_DELETE) }
            return true
        }

        override fun deleteSurroundingTextInCodePoints(beforeLength: Int, afterLength: Int): Boolean =
            deleteSurroundingText(beforeLength, afterLength)

        override fun performEditorAction(actionCode: Int): Boolean {
            if (textMultiline && actionCode == EditorInfo.IME_ACTION_NONE) {
                finishComposingText()
                return insertText("\n")
            }
            if (actionCode != EditorInfo.IME_ACTION_DONE) return super.performEditorAction(actionCode)
            finishComposingText()
            sendKey(Native.KEY_ESCAPE)
            updateKeyboard(false)
            return true
        }
    }
}
