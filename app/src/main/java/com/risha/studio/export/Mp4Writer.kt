package com.risha.studio.export

import android.graphics.Bitmap
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.media.MediaMuxer
import java.io.File
import java.nio.ByteBuffer

/**
 * كاتب MP4 لريشة: فيديو H.264 من صور Bitmap (تحويل RGB→YUV420 على المعالج، بلا GL) وصوت AAC من PCM 16-بت.
 * يكتب إطاراً إطاراً فلا يحمل الفيديو كله في الذاكرة. الصوت (إن وُجد) يُرمّز أولاً لأنه صغير.
 */
class Mp4Writer(private val file: File, val width: Int, val height: Int, private val fps: Int, private val bitrate: Int = width * height * 4, private val webm: Boolean = false) {
    private val mime get() = if (webm) MediaFormat.MIMETYPE_VIDEO_VP8 else MediaFormat.MIMETYPE_VIDEO_AVC
    private var codec: MediaCodec? = null
    private var muxer: MediaMuxer? = null
    private var videoTrack = -1
    private var started = false
    private var frames = 0
    private var lastUs = 0L
    private val info = MediaCodec.BufferInfo()
    private val audioSamples = ArrayList<Pair<ByteArray, MediaCodec.BufferInfo>>()
    private var audioFormat: MediaFormat? = null
    private var y = ByteArray(0); private var u = ByteArray(0); private var v = ByteArray(0)
    private var argb = IntArray(0)

    /** يرمّز الصوت مسبقاً (PCM أحادي 16-بت). */
    fun setAudio(pcm: ShortArray, sampleRate: Int) {
        if (pcm.isEmpty() || webm) return // WebM لا يقبل AAC؛ فيديو WebM يُكتب بلا صوت
        val fmt = MediaFormat.createAudioFormat(MediaFormat.MIMETYPE_AUDIO_AAC, sampleRate, 1).apply {
            setInteger(MediaFormat.KEY_AAC_PROFILE, MediaCodecInfo.CodecProfileLevel.AACObjectLC)
            setInteger(MediaFormat.KEY_BIT_RATE, 96_000)
            setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, 16384)
        }
        val c = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_AUDIO_AAC)
        try {
            c.configure(fmt, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE); c.start()
            var pos = 0; var eos = false; val inf = MediaCodec.BufferInfo()
            while (true) {
                if (!eos) {
                    val i = c.dequeueInputBuffer(10_000)
                    if (i >= 0) {
                        val buf = c.getInputBuffer(i)!!; buf.clear(); buf.order(java.nio.ByteOrder.nativeOrder())
                        val n = minOf(buf.capacity() / 2, pcm.size - pos)
                        if (n <= 0) { c.queueInputBuffer(i, 0, 0, pos * 1_000_000L / sampleRate, MediaCodec.BUFFER_FLAG_END_OF_STREAM); eos = true }
                        else { for (k in 0 until n) buf.putShort(pcm[pos + k]); c.queueInputBuffer(i, 0, n * 2, pos * 1_000_000L / sampleRate, 0); pos += n }
                    }
                }
                val o = c.dequeueOutputBuffer(inf, 10_000)
                when {
                    o == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED -> audioFormat = c.outputFormat
                    o >= 0 -> {
                        if (inf.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG == 0 && inf.size > 0) {
                            val b = c.getOutputBuffer(o)!!; val bytes = ByteArray(inf.size); b.position(inf.offset); b.get(bytes)
                            audioSamples += bytes to MediaCodec.BufferInfo().apply { set(0, inf.size, inf.presentationTimeUs, inf.flags) }
                        }
                        c.releaseOutputBuffer(o, false)
                        if (inf.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0) break
                    }
                }
            }
        } finally { runCatching { c.stop() }; c.release() }
    }

    fun start() {
        file.parentFile?.mkdirs(); file.delete()
        val fmt = MediaFormat.createVideoFormat(mime, width, height).apply {
            setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420Flexible)
            setInteger(MediaFormat.KEY_BIT_RATE, bitrate.coerceIn(1_000_000, 80_000_000))
            setInteger(MediaFormat.KEY_FRAME_RATE, fps)
            setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 1)
        }
        if (android.media.MediaCodecList(android.media.MediaCodecList.REGULAR_CODECS).findEncoderForFormat(fmt) == null)
            throw IllegalStateException(if (webm) "جهازك لا يحوي مرمّز VP8 لصيغة WebM؛ استخدم MP4 أو تسلسل PNG" else "جهازك لا يحوي مرمّز H.264 بهذا المقاس")
        val c = MediaCodec.createEncoderByType(mime)
        try { c.configure(fmt, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE) } catch (e: Exception) { c.release(); throw IllegalStateException("مرمّز الفيديو بالجهاز رفض المقاس ${width}x$height: ${e.message}") }
        c.start()
        codec = c
        muxer = MediaMuxer(file.absolutePath, if (webm) MediaMuxer.OutputFormat.MUXER_OUTPUT_WEBM else MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4)
        y = ByteArray(width * height); u = ByteArray(width * height / 4); v = ByteArray(width * height / 4); argb = IntArray(width * height)
    }

    /** يضيف إطاراً (مقاسه يجب أن يساوي مقاس الفيديو). */
    fun frame(b: Bitmap, us: Long = frames * 1_000_000L / fps) {
        val c = codec ?: error("الكاتب لم يبدأ")
        require(b.width == width && b.height == height) { "مقاس الإطار ${b.width}x${b.height} لا يطابق ${width}x$height" }
        b.getPixels(argb, 0, width, 0, 0, width, height)
        toYuv()
        val idx = input(c)
        val image = c.getInputImage(idx) ?: error("مرمّز الفيديو لا يعطي صورة YUV")
        val arrays = arrayOf(y, u, v)
        image.planes.forEachIndexed { p, plane ->
            val w = if (p == 0) width else width / 2; val h = if (p == 0) height else height / 2
            val buf = plane.buffer; val start = buf.position(); val src = arrays[p]
            if (plane.pixelStride == 1 && plane.rowStride == w) { buf.put(src, 0, w * h) }
            else for (row in 0 until h) { val ro = start + row * plane.rowStride; val so = row * w; for (x in 0 until w) buf.put(ro + x * plane.pixelStride, src[so + x]) }
        }
        c.queueInputBuffer(idx, 0, width * height * 3 / 2, us, 0)
        lastUs = us
        frames++
        drain(false)
    }

    fun finish() {
        val c = codec ?: return
        c.queueInputBuffer(input(c), 0, 0, lastUs + 1_000_000L / fps, MediaCodec.BUFFER_FLAG_END_OF_STREAM)
        drain(true)
        check(started) { "المرمّز لم يخرج أي إطار" }
        muxer?.stop()
        release()
    }

    fun release() {
        runCatching { codec?.stop() }; runCatching { codec?.release() }; runCatching { muxer?.release() }
        codec = null; muxer = null
    }

    private fun input(c: MediaCodec): Int {
        val deadline = System.nanoTime() + 8_000_000_000L
        while (true) {
            val i = c.dequeueInputBuffer(10_000); if (i >= 0) return i
            drain(false)
            check(System.nanoTime() < deadline) { "مرمّز الفيديو توقف عن الاستجابة" }
        }
    }

    private fun drain(end: Boolean) {
        val c = codec!!; val m = muxer!!
        while (true) {
            val o = c.dequeueOutputBuffer(info, if (end) 10_000 else 0)
            when {
                o == MediaCodec.INFO_TRY_AGAIN_LATER -> if (!end) return
                o == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED -> {
                    videoTrack = m.addTrack(c.outputFormat)
                    val at = audioFormat?.let { m.addTrack(it) } ?: -1
                    m.start(); started = true
                    if (at >= 0) { for ((bytes, inf) in audioSamples) m.writeSampleData(at, ByteBuffer.wrap(bytes), inf); audioSamples.clear() }
                }
                o >= 0 -> {
                    val buf = c.getOutputBuffer(o)!!
                    if (info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG != 0) info.size = 0
                    if (info.size > 0 && started) { buf.position(info.offset); buf.limit(info.offset + info.size); m.writeSampleData(videoTrack, buf, info) }
                    c.releaseOutputBuffer(o, false)
                    if (info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0) return
                }
            }
        }
    }

    /** RGB → YUV420 (BT.601 مدى محدود)، مع متوسط 2×2 للونين. */
    private fun toYuv() {
        val w = width; val h = height
        for (j in 0 until h) { val r0 = j * w; for (i in 0 until w) { val c = argb[r0 + i]; val r = (c shr 16) and 255; val g = (c shr 8) and 255; val b = c and 255; y[r0 + i] = (((66 * r + 129 * g + 25 * b + 128) shr 8) + 16).toByte() } }
        var k = 0
        for (j in 0 until h step 2) for (i in 0 until w step 2) {
            var r = 0; var g = 0; var b = 0
            for (dy in 0..1) for (dx in 0..1) { val c = argb[(j + dy).coerceAtMost(h - 1) * w + (i + dx).coerceAtMost(w - 1)]; r += (c shr 16) and 255; g += (c shr 8) and 255; b += c and 255 }
            r /= 4; g /= 4; b /= 4
            u[k] = (((-38 * r - 74 * g + 112 * b + 128) shr 8) + 128).toByte()
            v[k] = (((112 * r - 94 * g - 18 * b + 128) shr 8) + 128).toByte()
            k++
        }
    }
}
