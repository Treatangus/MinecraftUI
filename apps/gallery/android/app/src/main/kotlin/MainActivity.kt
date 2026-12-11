package dev.minecraftui.gallery

import android.app.Activity
import android.content.res.Configuration
import android.media.AudioManager
import android.os.Bundle
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.widget.FrameLayout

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
        GalleryWindow.configure(window, content)
        setContentView(content)
        content.requestApplyInsets()
        gallery.requestFocus()
    }

    override fun onConfigurationChanged(config: Configuration) {
        super.onConfigurationChanged(config)
        // 保留同一个场景，Surface 以新的尺寸重新布局。
        if (hasWindowFocus()) GalleryWindow.hideSystemBars(window)
        content.requestApplyInsets()
        gallery.refreshViewport()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) GalleryWindow.hideSystemBars(window)
    }

    override fun onResume() {
        super.onResume()
        gallery.resume()
    }

    override fun onPause() {
        gallery.pause()
        super.onPause()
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
