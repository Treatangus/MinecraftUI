package dev.minecraftui.gallery

import android.graphics.PixelFormat
import android.media.ImageReader
import android.os.SystemClock
import dev.minecraftui.android.Native

/** 从真实 ANativeWindow 读取应用交付的像素。同一路径、同一时刻对照保留帧与清缓存后的全量帧。 */
internal class RenderChecks(
    /** 用于渲染对照的独立窗口句柄。 */
    private val window: Long,
    /** 期望实际绘制的渲染模式。 */
    private val mode: String
) {
    /** 多个窗口共用的真实渲染路径断言。 */
    companion object {
        /** 自动和强制 GPU 模式都必须实际提交过 Vulkan 像素。仅复用旧帧不计入绘制。 */
        fun verify(mode: String, status: String, expectSwapchainAttempt: Boolean = false) {
            val fields = status.substringBefore(" adapter=").split(" ").associate {
                it.substringBefore('=') to it.substringAfter('=')
            }
            val cpu = fields.getValue("cpu").toLong()
            val gpu = fields.getValue("vulkan").toLong()
            check(fields["mode"].equals(mode, ignoreCase = true) && fields["issue"] == "none") { status }
            if (expectSwapchainAttempt) {
                // 普通窗口应有成功的直呈提交，或记录了明确的回退原因。
                val direct = fields.getValue("swapchain").toLong() > 0
                val fallback = fields.getValue("direct_issue") != "none"
                check(direct || fallback) { status }
            }
            if (mode == "cpu") {
                check(cpu > 0 && gpu == 0L) { status }
            } else {
                check(gpu > 0 && cpu == 0L && status.contains("(Vulkan ")) { status }
            }
        }
    }

    /** 查询窗口的累计提交统计并核验实际绘制后端。 */
    fun status(): String = checkNotNull(Native.renderStatus(window)).also { verify(mode, it) }

    /** 覆盖首次绘制、状态切换、暂停恢复、窗口旋转和密度变化。 */
    fun compare(toggle: () -> Unit) {
        ImageReader.newInstance(390, 820, PixelFormat.RGBA_8888, 2).use { reader ->
            Native.resize(window, 390f, 820f)
            val begin = SystemClock.uptimeMillis()
            check(Native.render(window, reader.surface, 0f, begin) == -2L)
            val before = reader.compareAt(begin, 1f)
            toggle()
            val after = SystemClock.uptimeMillis() + 250
            check(!before.contentEquals(reader.compareAt(after, 1f))) { "$mode did not paint the switch" }
            reader.compareAt(after + 16, 1f)
            Native.pause(window)
            Native.resume(window)
            reader.compareAt(after + 32, 1f)
        }

        // 同一个窗口换成横屏 Surface 并改变密度，旧像素和行步长都不能沿用。
        ImageReader.newInstance(1024, 512, PixelFormat.RGBA_8888, 2).use { reader ->
            reader.compareAt(SystemClock.uptimeMillis() + 500, 1.25f)
        }
    }

    /** 固定时间和密度，逐字节对比保留帧与释放缓存后的完整帧。 */
    private fun ImageReader.compareAt(time: Long, scale: Float): ByteArray {
        val retained = frame(time, scale)
        Native.trimMemory(window)
        val full = frame(time, scale)
        val mismatch = retained.indices.firstOrNull { retained[it] != full[it] }
        check(mismatch == null) { "$mode frame difference at $mismatch, scale=$scale" }
        return retained
    }

    /** 提交一帧并等待图像到达，去除行尾对齐填充后返回 RGBA 字节。 */
    private fun ImageReader.frame(time: Long, scale: Float): ByteArray {
        val delay = Native.render(window, surface, scale, time)
        check(delay != -2L) { "$mode failed to submit at scale $scale " + Native.renderStatus(window) }
        status()
        val deadline = SystemClock.uptimeMillis() + 3000
        while (SystemClock.uptimeMillis() < deadline) {
            val image = acquireNextImage()
            if (image == null) {
                SystemClock.sleep(4)
                continue
            }
            image.use {
                val plane = it.planes.single()
                check(plane.pixelStride == 4)
                val bytes = ByteArray(width * height * 4)
                val buffer = plane.buffer
                for (row in 0 until height) {
                    buffer.position(row * plane.rowStride)
                    buffer.get(bytes, row * width * 4, width * 4)
                }
                return bytes
            }
        }
        error("$mode did not post a frame")
    }
}
