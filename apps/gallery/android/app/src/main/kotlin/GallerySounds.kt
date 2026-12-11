package dev.minecraftui.gallery

import android.content.Context
import android.media.AudioAttributes
import android.media.SoundPool
import java.io.File
import java.io.FileInputStream
import java.io.IOException

internal class GallerySounds(context: Context) {
    private val pool = SoundPool.Builder()
        .setMaxStreams(MAX_STREAMS)
        .setAudioAttributes(
            // 游戏内音效跟随媒体音量，不依赖铃声通道。
            AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_MEDIA)
                .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                .build(),
        )
        .build()
    private val samples = IntArray(4)
    private val ready = mutableSetOf<Int>()
    private val streams = IntArray(MAX_STREAMS)
    private var nextStream = 0

    init {
        pool.setOnLoadCompleteListener { _, id, status ->
            if (status == 0) ready.add(id)
        }
        samples[1] = load(context, "button.ogg")
        samples[2] = load(context, "click.ogg")
        samples[3] = load(context, "toast.ogg")
    }

    private fun load(context: Context, path: String): Int {
        try {
            context.assets.openFd(path).use { return pool.load(it, 1) }
        } catch (_: IOException) {
            // APK 中受压缩的资源改用临时文件，SoundPool 会持有自己的文件引用。
            return try {
                val file = File.createTempFile("gallery-effect-", ".ogg", context.cacheDir)
                try {
                    context.assets.open(path).use { asset ->
                        file.outputStream().use { asset.copyTo(it) }
                    }
                    FileInputStream(file).use { pool.load(it.fd, 0, file.length(), 1) }
                } finally {
                    file.delete()
                }
            } catch (_: IOException) {
                0
            }
        }
    }

    fun play(request: Int) {
        val effect = request and 0xff
        val sample = samples.getOrNull(effect) ?: return
        val volume = (request ushr 8).coerceIn(0, 100) / 100f
        if (sample !in ready || volume == 0f) return
        val stream = pool.play(sample, volume, volume, 1, 0, 1f)
        if (stream != 0) {
            streams[nextStream] = stream
            nextStream = (nextStream + 1) % streams.size
        }
    }

    fun pause() {
        for (index in streams.indices) {
            val stream = streams[index]
            if (stream != 0) pool.stop(stream)
            streams[index] = 0
        }
        nextStream = 0
    }

    fun close() {
        pause()
        pool.setOnLoadCompleteListener(null)
        pool.release()
    }

    private companion object {
        const val MAX_STREAMS = 4
    }
}
