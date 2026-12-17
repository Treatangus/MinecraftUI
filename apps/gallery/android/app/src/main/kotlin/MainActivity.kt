package dev.minecraftui.gallery

import android.app.Activity
import android.content.ComponentCallbacks2
import android.content.res.Configuration
import android.media.AudioManager
import android.os.Build
import android.os.Bundle
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.widget.FrameLayout
import android.window.OnBackInvokedDispatcher

class MainActivity : Activity() {
    private lateinit var gallery: GallerySurface
    private lateinit var content: FrameLayout

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        volumeControlStream = AudioManager.STREAM_MUSIC
        val saved = state?.takeIf { it.containsKey(GALLERY_STATE) }?.getLong(GALLERY_STATE)
        gallery = GallerySurface(this, saved, files::open)
        state?.getString(NAVIGATION_STATE)?.let(gallery::restoreNavigation)
        content = FrameLayout(this).apply {
            addView(gallery, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        }
        GalleryWindow.configure(window, content, gallery)
        setContentView(content)
        GalleryWindow.applySystemBars(window)
        content.requestApplyInsets()
        gallery.requestFocus()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            onBackInvokedDispatcher.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT) {
                // 先关闭顶层弹窗或编辑焦点，再按系统惯例离开当前页面。
                if (!gallery.handleBack() && !(isTaskRoot && moveTaskToBack(false))) {
                    finishAfterTransition()
                }
            }
        }
    }

    override fun onConfigurationChanged(config: Configuration) {
        super.onConfigurationChanged(config)
        // 保留同一个场景，Surface 以新的尺寸重新布局。
        GalleryWindow.applySystemBars(window)
        content.requestApplyInsets()
        gallery.refreshViewport()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) {
            GalleryWindow.applySystemBars(window)
            content.requestApplyInsets()
        }
    }

    override fun onResume() {
        super.onResume()
        gallery.resume()
    }

    override fun onPause() {
        gallery.pause()
        super.onPause()
    }

    @Suppress("DEPRECATION")
    @Deprecated("用于 Android 12 及更早版本的返回键。")
    override fun onBackPressed() {
        if (!gallery.handleBack()) super.onBackPressed()
    }

    @Suppress("DEPRECATION")
    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        if (level >= ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW && ::gallery.isInitialized) {
            gallery.trimMemory()
        }
    }

    @Suppress("DEPRECATION")
    @Deprecated("旧系统收到内存压力时释放可再生资源。")
    override fun onLowMemory() {
        super.onLowMemory()
        if (::gallery.isInitialized) gallery.trimMemory()
    }

    @Deprecated("The Gallery uses a platform Activity without AndroidX.")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: android.content.Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        files.receive(requestCode, resultCode, data)
    }

    override fun onSaveInstanceState(state: Bundle) {
        state.putLong(GALLERY_STATE, gallery.snapshot())
        state.putString(NAVIGATION_STATE, gallery.snapshotNavigation())
        super.onSaveInstanceState(state)
    }

    override fun onDestroy() {
        gallery.close()
        super.onDestroy()
    }

    private val files = GalleryFiles(this) { id, status, selections, bytes ->
        gallery.finishFilePicker(id, status, selections, bytes)
    }

    private companion object {
        const val GALLERY_STATE = "dev.minecraftui.gallery.state"
        const val NAVIGATION_STATE = "dev.minecraftui.gallery.navigation"
    }
}
