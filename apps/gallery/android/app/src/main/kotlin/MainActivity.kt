package dev.minecraftui.gallery

import android.os.Bundle
import dev.minecraftui.android.MinecraftActivity

/** Gallery 仅选择自己的原生入口，并兼容旧版拆开保存的两个字段。 */
class MainActivity : MinecraftActivity("minecraftui_gallery_android") {
    /** 桌面长按图标选择专用启动项。普通启动仍然使用稳定路径。 */
    override fun useVulkanSwapchain(): Boolean = intent?.action == "dev.minecraftui.gallery.SWAPCHAIN"

    override fun restoreWindowState(state: Bundle): String? {
        super.restoreWindowState(state)?.let { return it }
        val old = "dev.minecraftui.gallery.state"
        if (!state.containsKey(old)) return null
        return state.getLong(old).toString() + "\n" +
            state.getString("dev.minecraftui.gallery.navigation").orEmpty()
    }
}
