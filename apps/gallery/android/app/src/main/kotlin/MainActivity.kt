package dev.minecraftui.gallery

import android.os.Bundle
import dev.minecraftui.android.MinecraftActivity

/** Gallery 仅选择自己的原生入口，并兼容旧版拆开保存的两个字段。 */
class MainActivity : MinecraftActivity("minecraftui_gallery_android") {
    /** 普通启动沿用宿主默认策略，两个快捷方式可在同一台设备上对照呈现路径。 */
    override fun useVulkanSwapchain(): Boolean = when (intent?.action) {
        "dev.minecraftui.gallery.BUFFER" -> false
        "dev.minecraftui.gallery.SWAPCHAIN" -> true
        else -> super.useVulkanSwapchain()
    }

    /** 优先恢复统一窗口快照，旧版状态则合并选项与导航两项数据。 */
    override fun restoreWindowState(state: Bundle): String? {
        super.restoreWindowState(state)?.let { return it }
        val old = "dev.minecraftui.gallery.state"
        if (!state.containsKey(old)) return null
        return state.getLong(old).toString() + "\n" +
            state.getString("dev.minecraftui.gallery.navigation").orEmpty()
    }
}
