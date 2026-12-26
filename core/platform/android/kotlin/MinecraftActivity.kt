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
abstract class MinecraftActivity(private val libraryName: String) : Activity() {
    private lateinit var surfaceView: MinecraftSurface
    private lateinit var content: FrameLayout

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

    override fun onConfigurationChanged(config: Configuration) {
        super.onConfigurationChanged(config)
        // 保留同一个场景，Surface 以新的尺寸重新布局。
        WindowInsetsPolicy.applySystemBars(window)
        content.requestApplyInsets()
        surfaceView.refreshViewport()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) {
            WindowInsetsPolicy.applySystemBars(window)
            content.requestApplyInsets()
        }
    }

    override fun onResume() {
        super.onResume()
        surfaceView.resume()
    }

    override fun onPause() {
        surfaceView.pause()
        super.onPause()
    }

    @Suppress("DEPRECATION")
    @Deprecated("用于 Android 12 及更早版本的返回键。")
    override fun onBackPressed() {
        if (!surfaceView.handleBack()) super.onBackPressed()
    }

    @Suppress("DEPRECATION")
    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        if (level >= ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW && ::surfaceView.isInitialized) {
            surfaceView.trimMemory()
        }
    }

    @Suppress("DEPRECATION")
    @Deprecated("旧系统收到内存压力时释放可再生资源。")
    override fun onLowMemory() {
        super.onLowMemory()
        if (::surfaceView.isInitialized) surfaceView.trimMemory()
    }

    @Deprecated("使用系统文档选择器，保留旧系统的结果回传接口。")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: android.content.Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        files.receive(requestCode, resultCode, data)
    }

    /** 应用可在这里读取升级前的 Bundle，转换为当前入口接受的状态。 */
    /** 仅在创建窗口时选择，默认保留稳定的离屏渲染与缓冲区提交路径。 */
    protected open fun useVulkanSwapchain(): Boolean = false

    protected open fun restoreWindowState(state: Bundle): String? = state.getString(WINDOW_STATE)

    override fun onSaveInstanceState(state: Bundle) {
        surfaceView.snapshot()?.let { state.putString(WINDOW_STATE, it) }
        super.onSaveInstanceState(state)
    }

    override fun onDestroy() {
        surfaceView.close()
        super.onDestroy()
    }

    private val files = FilePicker(this) { id, status, selections, bytes ->
        surfaceView.finishFilePicker(id, status, selections, bytes)
    }

    private companion object {
        const val WINDOW_STATE = "dev.minecraftui.android.window"
    }
}
