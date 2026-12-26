package dev.minecraftui.android

import android.content.res.Configuration
import android.os.Build
import android.view.View
import android.view.Window
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.view.WindowManager.LayoutParams

internal object WindowInsetsPolicy {
    fun configure(window: Window, content: View, surfaceView: MinecraftSurface) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            window.attributes = window.attributes.apply {
                layoutInDisplayCutoutMode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                    LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
                } else {
                    LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
                }
            }
        }

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            @Suppress("DEPRECATION")
            window.setDecorFitsSystemWindows(false)
        }
        content.setOnApplyWindowInsetsListener { view, insets ->
            // 旧系统由清单中的 adjustResize 处理键盘高度。
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                val keyboard = insets.getInsets(WindowInsets.Type.ime())
                view.setPadding(keyboard.left, keyboard.top, keyboard.right, keyboard.bottom)
            }
            applySafeInsets(view, insets, surfaceView)
            insets
        }
    }

    @Suppress("DEPRECATION")
    private fun applySafeInsets(view: View, insets: WindowInsets, surfaceView: MinecraftSurface) {
        val statusHeight = when {
            view.resources.configuration.orientation == Configuration.ORIENTATION_LANDSCAPE -> 0
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.R ->
                insets.getInsetsIgnoringVisibility(WindowInsets.Type.statusBars()).top
            else -> maxOf(insets.systemWindowInsetTop, insets.stableInsetTop)
        }
        val cutout = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) insets.displayCutout else null
        // 返回整块窗口的安全范围。键盘已由宿主让出空间，避免正文再次缩小。
        surfaceView.setSafeArea(
            ((cutout?.safeInsetLeft ?: 0) - view.paddingLeft).coerceAtLeast(0),
            (maxOf(statusHeight, cutout?.safeInsetTop ?: 0) - view.paddingTop).coerceAtLeast(0),
            ((cutout?.safeInsetRight ?: 0) - view.paddingRight).coerceAtLeast(0),
            ((cutout?.safeInsetBottom ?: 0) - view.paddingBottom).coerceAtLeast(0),
        )
    }

    @Suppress("DEPRECATION")
    fun applySystemBars(window: Window) {
        val landscape = window.context.resources.configuration.orientation == Configuration.ORIENTATION_LANDSCAPE
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            window.insetsController?.apply {
                systemBarsBehavior = WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
                hide(WindowInsets.Type.navigationBars())
                val status = WindowInsets.Type.statusBars()
                val light = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
                setSystemBarsAppearance(if (landscape) 0 else light, light)
                if (landscape) hide(status) else show(status)
            }
        } else {
            // 旧版也在透明状态栏下绘制，使顶栏的内边距成为唯一的顶部避让。
            val flags = View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY or View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or
                View.SYSTEM_UI_FLAG_LAYOUT_STABLE or View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
            window.decorView.systemUiVisibility = flags or
                if (landscape) View.SYSTEM_UI_FLAG_FULLSCREEN else View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR
        }
    }
}
