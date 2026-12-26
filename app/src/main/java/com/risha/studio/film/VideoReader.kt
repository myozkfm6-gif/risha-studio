package com.risha.studio.film

import android.content.Context
import android.graphics.Bitmap
import android.graphics.ImageFormat
import android.graphics.Matrix
import android.media.*
import android.net.Uri
import java.io.File

/** يقرا إطارات فيديو بالتسلسل (فك مستمر بدون رجوع)، ويقفز لأقرب إطار مفتاحي بس من يحتاج. */
class VideoReader(private val ctx: Context, private val path: String) : AutoCloseable {
    private val meta = MediaMetadataRetriever().apply { open(ctx, path, this) }
    private fun m(k: Int) = meta.extractMetadata(k)?.toLongOrNull() ?: 0L
    val seconds = m(MediaMetadataRetriever.METADATA_KEY_DURATION) / 1000f
    private val turn = m(MediaMetadataRetriever.METADATA_KEY_VIDEO_ROTATION).toInt()
    private val rw = m(MediaMetadataRetriever.METADATA_KEY_VIDEO_WIDTH).toInt(); private val rh = m(MediaMetadataRetriever.METADATA_KEY_VIDEO_HEIGHT).toInt()
    val width = if (turn % 180 == 0) rw else rh; val height = if (turn % 180 == 0) rh else rw
    val hasSound = meta.extractMetadata(MediaMetadataRetriever.METADATA_KEY_HAS_AUDIO) == "yes"
    private var ex: MediaExtractor? = null; private var codec: MediaCodec? = null; private val info = MediaCodec.BufferInfo()
    private var last = -1L; private var eos = false; private var broken = false; private var shown: Bitmap? = null; private var side = 0

    /** الصورة عند ثانية، أطول ضلع [max]. الصورة المرجعة ملك القارئ وتبقى صالحة لحد الطلب الجاي. */
    @Synchronized fun at(sec: Float, max: Int): Bitmap? {
        val us = (sec.coerceIn(0f, maxOf(0f, seconds - 0.001f)) * 1e6).toLong()
        if (!broken) runCatching { decode(us, max) }.onSuccess { if (it != null) return it }.onFailure { broken = true; stop() }
        val k = minOf(1f, max / maxOf(width, height, 1).toFloat())
        val b = if (android.os.Build.VERSION.SDK_INT >= 27) meta.getScaledFrameAtTime(us, MediaMetadataRetriever.OPTION_CLOSEST, (width * k).toInt().coerceAtLeast(16), (height * k).toInt().coerceAtLeast(16)) else meta.getFrameAtTime(us, MediaMetadataRetriever.OPTION_CLOSEST)
        if (b != null) shown = b
        return b ?: shown
    }

    private fun decode(us: Long, max: Int): Bitmap? {
        val tol = 8_000L
        if (shown != null && side == max && last in (us - tol)..(us + tol)) return shown
        if (codec == null) start()
        val c = codec!!; val e = ex!!
        if (last < 0 || us < last - tol || us > last + 1_500_000L) { e.seekTo(us, MediaExtractor.SEEK_TO_PREVIOUS_SYNC); c.flush(); eos = false; last = -1 }
        side = max; var idle = 0
        while (idle < 200) {
            if (!eos) { val i = c.dequeueInputBuffer(2_000); if (i >= 0) { val n = e.readSampleData(c.getInputBuffer(i)!!, 0)
                if (n < 0) { c.queueInputBuffer(i, 0, 0, 0, MediaCodec.BUFFER_FLAG_END_OF_STREAM); eos = true } else { c.queueInputBuffer(i, 0, n, e.sampleTime, 0); e.advance() } } }
            val o = c.dequeueOutputBuffer(info, 5_000)
            if (o < 0) { idle++; continue }; idle = 0
            val end = info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0
            val good = info.size > 0 && (info.presentationTimeUs >= us - tol || end)
            if (good) { val img = c.getOutputImage(o) ?: throw IllegalStateException("no image")
                check(img.format == ImageFormat.YUV_420_888) { "10bit" }
                shown = convert(img, max); last = info.presentationTimeUs; img.close(); c.releaseOutputBuffer(o, false); return shown }
            c.releaseOutputBuffer(o, false)
            if (end) return shown
        }
        throw IllegalStateException("decoder stalled")
    }
    private fun start() {
        val e = MediaExtractor(); if (path.startsWith("content:")) e.setDataSource(ctx, Uri.parse(path), null) else e.setDataSource(path)
        val t = (0 until e.trackCount).first { e.getTrackFormat(it).getString(MediaFormat.KEY_MIME)?.startsWith("video/") == true }; e.selectTrack(t)
        val f = e.getTrackFormat(t); f.setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420Flexible)
        ex = e; codec = MediaCodec.createDecoderByType(f.getString(MediaFormat.KEY_MIME)!!).apply { configure(f, null, null, 0); start() }
    }
    private fun stop() { runCatching { codec?.stop() }; runCatching { codec?.release() }; runCatching { ex?.release() }; codec = null; ex = null; last = -1 }
    private var px = IntArray(0)
    private fun convert(i: Image, max: Int): Bitmap {
        val c = i.cropRect; val w = c.width(); val h = c.height(); val k = minOf(1f, max / maxOf(w, h).toFloat()); val dw = (w * k).toInt().coerceAtLeast(2); val dh = (h * k).toInt().coerceAtLeast(2)
        if (px.size < dw * dh) px = IntArray(dw * dh)
        val (y, u, v) = i.planes
        yuv(Plane(y.buffer, y.rowStride, y.pixelStride), Plane(u.buffer, u.rowStride, u.pixelStride), Plane(v.buffer, v.rowStride, v.pixelStride), c.left, c.top, w, h, px, dw, dh, maxOf(w, h) >= 1280)
        val b = Bitmap.createBitmap(px, dw, dh, Bitmap.Config.ARGB_8888)
        return if (turn == 0) b else Bitmap.createBitmap(b, 0, 0, dw, dh, Matrix().apply { postRotate(turn.toFloat()) }, true)
    }
    override fun close() { stop(); runCatching { meta.release() } }

    class Plane(val b: java.nio.ByteBuffer, val row: Int, val px: Int)
    companion object {
        fun open(ctx: Context, path: String, r: MediaMetadataRetriever) { if (path.startsWith("content:")) r.setDataSource(ctx, Uri.parse(path)) else r.setDataSource(File(path).path) }
        /** YUV420 لألوان شاشة، مع تصغير. الفيديو العالي BT.709 والقديم BT.601. */
        fun yuv(y: Plane, u: Plane, v: Plane, x0: Int, y0: Int, w: Int, h: Int, out: IntArray, dw: Int, dh: Int, hd: Boolean) {
            val rv = if (hd) 1836 else 1634; val gu = if (hd) 218 else 401; val gv = if (hd) 546 else 832; val bu = if (hd) 2163 else 2066
            val sx = IntArray(dw) { x0 + ((it + 0.5f) * w / dw).toInt() }
            for (j in 0 until dh) {
                val r = y0 + ((j + 0.5f) * h / dh).toInt(); val a = r * y.row; val b = (r shr 1) * u.row; val c = (r shr 1) * v.row; var o = j * dw
                for (x in sx) {
                    val l = 1192 * ((y.b.get(a + x * y.px).toInt() and 255) - 16).coerceAtLeast(0); val hx = x shr 1
                    val cu = (u.b.get(b + hx * u.px).toInt() and 255) - 128; val cv = (v.b.get(c + hx * v.px).toInt() and 255) - 128
                    val rr = (l + rv * cv) shr 10; val gg = (l - gu * cu - gv * cv) shr 10; val bb = (l + bu * cu) shr 10
                    out[o++] = -0x1000000 or ((if (rr < 0) 0 else if (rr > 255) 255 else rr) shl 16) or ((if (gg < 0) 0 else if (gg > 255) 255 else gg) shl 8) or (if (bb < 0) 0 else if (bb > 255) 255 else bb)
                }
            }
        }
    }
}
