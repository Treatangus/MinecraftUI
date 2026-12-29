package dev.minecraftui.gallery

import android.app.Activity
import android.app.Instrumentation
import android.content.Intent
import android.os.Bundle
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityNodeInfo
import android.view.inputmethod.EditorInfo
import dev.minecraftui.android.EditingState
import dev.minecraftui.android.MinecraftSurface
import dev.minecraftui.android.Native
import dev.minecraftui.android.TextClipboard

/** 仅由 checks 变体打包。使用真实窗口、无障碍节点及输入连接，所有数据留在测试包内。 */
class WindowChecks : Instrumentation() {
    /** 汇总本次设备验证中的窗口提交统计。 */
    private val report = StringBuilder()

    /** 模拟旧版快照中的选项位和两个数值字段。 */
    private val options = 1L or (65L shl 8) or (51L shl 16)
    /** 为指定页面生成旧版导航快照，初始选中搜索项。 */
    private fun navigation(page: String) = "3\t$page\tzh-Hans\t0\t0\t0\t0\t\tsearch\t1\t0"

    /** 初始化测试环境后启动检查线程。 */
    override fun onCreate(arguments: Bundle?) {
        super.onCreate(arguments)
        start()
    }

    /** 首次创建页面时注入旧版状态以验证迁移流程。 */
    override fun callActivityOnCreate(activity: Activity, state: Bundle?) {
        // 从旧版两个 Bundle 字段启动，验证升级后仍能回到所选的自定义 View。
        val saved = state ?: Bundle().apply {
            putLong("dev.minecraftui.gallery.state", options)
            putString("dev.minecraftui.gallery.navigation", navigation("combinations"))
        }
        super.callActivityOnCreate(activity, saved)
    }

    /** 依次验证可见窗口及独立测试窗口，将统计和异常交还测试入口。 */
    override fun onStart() {
        val result = runCatching {
            val activity = startActivitySync(Intent(targetContext, MainActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            try {
                val status = firstSubmission(activity)
                report.appendLine("SurfaceView $status")
                RenderChecks.verify("auto", status, expectSwapchainAttempt = true)
                activateSearch()
                onUi {
                    val view = checkNotNull(activity.window.decorView.surface())
                    check(view.snapshot()?.contains("\tsearch\t") == true)
                    checkEditor(view)
                    checkClipboard()
                    checkFileRequests()
                }
                checkRendering()
            } finally {
                onUi { activity.finish() }
            }
        }
        val detail = result.exceptionOrNull()?.stackTraceToString() ?: "MinecraftUI device checks passed"
        finish(if (result.isSuccess) Activity.RESULT_OK else Activity.RESULT_CANCELED,
            Bundle().apply { putString("stream", "\n$report$detail\n") })
    }

    /** 在测试线程等待交换链首帧或回退后的首帧，避免阻塞主线程的补画回调。 */
    private fun firstSubmission(activity: Activity): String {
        val deadline = SystemClock.uptimeMillis() + 15000
        val submitted = Regex("""\b(cpu|vulkan)=[1-9]""")
        var status = ""
        while (SystemClock.uptimeMillis() < deadline) {
            onUi { status = activity.window.decorView.surface()?.renderStatus().orEmpty() }
            if (submitted.containsMatchIn(status)) return status
            SystemClock.sleep(50)
        }
        error("等待窗口首帧超时 $status")
    }

    /** 在主线程同步执行视图操作，并把失败带回测试线程。 */
    private fun onUi(block: () -> Unit) {
        var error: Throwable? = null
        runOnMainSync { error = runCatching(block).exceptionOrNull() }
        error?.let { throw it }
    }

    /** 递归查找当前视图树中的框架绘制视图。 */
    private fun View.surface(): MinecraftSurface? {
        if (this is MinecraftSurface) return this
        if (this is ViewGroup) {
            for (i in 0 until childCount) getChildAt(i).surface()?.let { return it }
        }
        return null
    }

    /** 在本应用的无障碍节点中寻找文字编辑器。 */
    private fun AccessibilityNodeInfo.editor(): AccessibilityNodeInfo? {
        if (className == "android.widget.EditText" && packageName == targetContext.packageName) return this
        for (i in 0 until childCount) getChild(i)?.editor()?.let { return it }
        return null
    }

    /** 等待可见编辑器并通过系统无障碍操作激活搜索框。 */
    private fun activateSearch() {
        val end = SystemClock.uptimeMillis() + 15000
        while (SystemClock.uptimeMillis() < end) {
            val input = uiAutomation.rootInActiveWindow?.editor()
            if (input?.performAction(AccessibilityNodeInfo.ACTION_CLICK) == true) return
            SystemClock.sleep(100)
        }
        error("Cannot activate the search field with accessibility")
    }

    /** 验证代理对删除、反向选区、预编辑提交和旧连接失效。 */
    private fun checkEditor(view: MinecraftSurface) {
        val info = EditorInfo()
        val editor = checkNotNull(view.onCreateInputConnection(info))
        check(info.imeOptions and EditorInfo.IME_MASK_ACTION == EditorInfo.IME_ACTION_DONE)
        /** 通过输入连接读取光标前的文本片段。 */
        fun before() = editor.getTextBeforeCursor(64, 0).toString()
        check(editor.commitText("A😀", 1) && before() == "A😀")
        check(editor.deleteSurroundingText(1, 0) && before() == "A")
        check(editor.commitText("😀", 1))
        check(editor.deleteSurroundingTextInCodePoints(1, 0) && before() == "A")
        check(editor.commitText("😀B", 1))
        check(editor.setSelection(3, 1) && editor.getSelectedText(0).toString() == "😀")
        check(editor.setComposingText("zh", 1))
        check(editor.setComposingText("中", 1) && editor.finishComposingText())
        check(before() == "A中" && editor.getTextAfterCursor(8, 0).toString() == "B")
        check(editor.performEditorAction(EditorInfo.IME_ACTION_DONE))
        check(!editor.commitText("stale", 1))
        view.pause()
        check(!editor.commitText("paused", 1))
        view.resume()
    }

    /** 创建独立的原生测试窗口，回调结束后保证销毁。 */
    private fun window(page: String, run: (Long) -> Unit) {
        val handle = Native.create("$options\n" + navigation(page))
        check(handle != 0L)
        try {
            Native.resume(handle)
            Native.resize(handle, 390f, 820f)
            run(handle)
        } finally {
            Native.destroy(handle)
        }
    }

    /** 按角色及标签查找可用控件，并通过语义接口触发点击。 */
    private fun click(handle: Long, role: String, label: String = "") {
        val nodes = Native.semanticNodes(handle).orEmpty().map { it.split('\t', limit = 10) }
        val item = nodes.firstOrNull { it[1] == role && it[9].contains(label) && it[7] == "0" }
        checkNotNull(item) { "Missing $role ($label) in " + nodes.map { it[9] } }
        check(Native.semanticAction(handle, item[0].toInt(), 0, SystemClock.uptimeMillis()))
    }

    /** 使用内存剪贴板验证复制、剪切失败、粘贴和会话失效。 */
    private fun checkClipboard() = window("combinations") { handle ->
        click(handle, "EditText")
        /** 读取当前编辑器快照，缺失活动会话时中止检查。 */
        fun state() = checkNotNull(EditingState.read(handle))
        val session = state().session
        /** 在测试进程内模拟剪贴板，避免改写设备上的用户内容。 */
        val memory = object : TextClipboard {
            /** 本次检查复制或剪切得到的文本。 */
            var content: String? = null
            /** 模拟系统是否允许写入剪贴板。 */
            var writable = true
            /** 返回本次测试保存的文本。 */
            override fun readText() = content
            /** 写入被拒绝时保留旧值并报告失败。 */
            override fun writeText(text: String): Boolean {
                if (writable) content = text
                return writable
            }
        }
        /** 沿用初始会话编号分发剪贴板操作以检查过期会话保护。 */
        fun transfer(action: Int) = Native.clipboard(handle, session, action, memory)
        check(Native.editText(handle, session, Native.COMMIT, 1, 0, "A😀B"))
        check(Native.editText(handle, session, Native.SET_SELECTION, 3, 1, ""))
        check(transfer(Native.COPY) && memory.content == "😀")
        memory.writable = false
        check(!transfer(Native.CUT) && state().text == "A😀B")
        memory.writable = true
        check(transfer(Native.CUT) && state().text == "AB")
        check(transfer(Native.PASTE) && state().text == "A😀B")
        Native.pause(handle)
        check(!transfer(Native.PASTE))
        Native.resume(handle)
        check(!transfer(Native.PASTE))
    }

    /** 渲染对照在测试线程使用独立窗口，不等待主线程的垂直同步。 */
    private fun checkRendering() {
        val engine = "MINECRAFTUI_RENDERER"
        val before = android.system.Os.getenv(engine)
        try {
            for (mode in listOf("cpu", "gpu", "auto")) {
                android.system.Os.setenv(engine, mode, true)
                val saved = "0\n" + navigation("combinations").replace("\tsearch\t", "\tnotifications\t")
                val handle = Native.create(saved)
                check(handle != 0L)
                try {
                    Native.resume(handle)
                    val checks = RenderChecks(handle, mode)
                    checks.compare { click(handle, "Switch", "好友上线") }
                    report.appendLine("ImageReader pairs=5 " + checks.status())
                } finally {
                    Native.destroy(handle)
                }
            }
        } finally {
            if (before == null) android.system.Os.unsetenv(engine) else android.system.Os.setenv(engine, before, true)
        }
    }

    /** 验证选择请求只消费一次，旧请求的结果不会终止新请求。 */
    private fun checkFileRequests() = window("MinecraftFileInput") { handle ->
        /** 触发多选请求并核验包含 PNG 类型过滤条件。 */
        fun request(): Long {
            click(handle, "Button", "选择文件")
            val fields = checkNotNull(Native.takeFilePickerRequest(handle)).split('\n', limit = 4)
            check(fields[1] == "1" && fields[3].contains(".png"))
            check(Native.takeFilePickerRequest(handle) == null)
            return fields.first().toLong()
        }
        /** 按编号模拟系统文件选择器取消。 */
        fun cancel(id: Long) = Native.finishFilePicker(handle, id, 1, emptyArray(), null)
        val first = request()
        cancel(first)
        Native.resize(handle, 391f, 820f)
        val second = request()
        check(first != second)
        cancel(first)
        cancel(second)
        Native.resize(handle, 390f, 820f)
        check(request() != second)
    }
}
