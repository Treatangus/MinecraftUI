package dev.minecraftui.android

import android.app.Activity
import android.content.ComponentCallbacks2
import android.content.res.Configuration
import android.media.AudioManager
import android.os.Build
import android.os.Bundle
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.widget.FrameLayout
import android.window.OnBackInvokedDispatcher
import java.io.FileDescriptor
import java.io.PrintWriter

/** 宿主只需声明包含应用入口的 Rust 动态库。每个 Activity 对应一个独立窗口。 */
abstract class MinecraftActivity(
    /** 包含当前应用入口和 JNI 导出函数的动态库名。 */
    private val libraryName: String
) : Activity() {
    /** 持有原生窗口句柄并接收系统输入的绘制视图。 */
    private lateinit var surfaceView: MinecraftSurface
    /** 负责为软键盘预留空间的根容器。 */
    private lateinit var content: FrameLayout

    /** 装入应用动态库，恢复窗口状态并绑定绘制视图和返回操作。 */
    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        System.loadLibrary(libraryName)
        volumeControlStream = AudioManager.STREAM_MUSIC
        surfaceView = MinecraftSurface(this, state?.let(::restoreWindowState), files::open, useVulkanSwapchain())
        content = FrameLayout(this).apply {
            addView(surfaceView, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        }
        WindowInsetsPolicy.configure(window, content, surfaceView)
        setContentView(content)
        WindowInsetsPolicy.applySystemBars(window)
        content.requestApplyInsets()
        surfaceView.requestFocus()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            onBackInvokedDispatcher.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT) {
                // 先关闭顶层弹窗或编辑焦点，再按系统惯例离开当前页面。
                if (!surfaceView.handleBack() && !(isTaskRoot && moveTaskToBack(false))) {
                    finishAfterTransition()
                }
            }
        }
    }

    /** 仅在 dumpsys 主动查询时读取窗口统计，不在绘制循环中写日志。 */
    override fun dump(prefix: String, fd: FileDescriptor?, writer: PrintWriter, args: Array<out String>?) {
        if (this::surfaceView.isInitialized) {
            writer.println("${prefix}MinecraftUI ${surfaceView.renderStatus()}")
        }
        if (args?.contains("minecraftui-render") != true) super.dump(prefix, fd, writer, args)
    }

    /** 配置变化后重新同步系统栏与布局，保留原有场景。 */
    override fun onConfigurationChanged(config: Configuration) {
        super.onConfigurationChanged(config)
        // 保留同一个场景，Surface 以新的尺寸重新布局。
        WindowInsetsPolicy.applySystemBars(window)
        content.requestApplyInsets()
        surfaceView.refreshViewport()
    }

    /** 窗口重新获得焦点时恢复系统栏样式并刷新安全边距。 */
    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) {
            WindowInsetsPolicy.applySystemBars(window)
            content.requestApplyInsets()
        }
    }

    /** 恢复前台窗口的输入和绘制调度。 */
    override fun onResume() {
        super.onResume()
        surfaceView.resume()
    }

    /** 进入后台前停止输入、绘制和反馈音。 */
    override fun onPause() {
        surfaceView.pause()
        super.onPause()
    }

    /** 旧系统优先把返回操作交给当前控件和弹窗处理。 */
    @Suppress("DEPRECATION")
    @Deprecated("用于 Android 12 及更早版本的返回键。")
    override fun onBackPressed() {
        if (!surfaceView.handleBack()) super.onBackPressed()
    }

    /** 系统报告内存紧张时通知窗口释放可再生缓存。 */
    @Suppress("DEPRECATION")
    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        if (level >= ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW && ::surfaceView.isInitialized) {
            surfaceView.trimMemory()
        }
    }

    /** 处理旧系统的低内存回调。 */
    @Suppress("DEPRECATION")
    @Deprecated("旧系统收到内存压力时释放可再生资源。")
    override fun onLowMemory() {
        super.onLowMemory()
        if (::surfaceView.isInitialized) surfaceView.trimMemory()
    }

    /** 将系统文档选择器的返回数据交还当前窗口。 */
    @Deprecated("使用系统文档选择器，保留旧系统的结果回传接口。")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: android.content.Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        files.receive(requestCode, resultCode, data)
    }

    /** 自动呈现时优先尝试 Vulkan 直呈。需要宿主缓冲区的应用可覆盖并返回 false。 */
    protected open fun useVulkanSwapchain(): Boolean = true

    /** 从保存的 Bundle 恢复窗口快照，子类可在此迁移旧格式。 */
    protected open fun restoreWindowState(state: Bundle): String? = state.getString(WINDOW_STATE)

    /** 将可恢复的原生窗口状态写入系统保存的 Bundle。 */
    override fun onSaveInstanceState(state: Bundle) {
        surfaceView.snapshot()?.let { state.putString(WINDOW_STATE, it) }
        super.onSaveInstanceState(state)
    }

    /** 在 Activity 销毁前解除窗口回调并释放原生资源。 */
    override fun onDestroy() {
        surfaceView.close()
        super.onDestroy()
    }

    /** 将系统文档选择结果回传给发起请求的视图。 */
    private val files = FilePicker(this) { id, status, selections, bytes ->
        surfaceView.finishFilePicker(id, status, selections, bytes)
    }

    /** 当前 Activity 保存窗口状态时使用的键。 */
    private companion object {
        /** 跨 Activity 重建传递原生快照的 Bundle 字段名。 */
        const val WINDOW_STATE = "dev.minecraftui.android.window"
    }
}
