package com.risha.studio.export

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.PorterDuff
import android.graphics.PorterDuffColorFilter
import android.graphics.Rect
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaCodecList
import android.media.MediaFormat
import com.risha.studio.engine.Project
import com.risha.studio.engine.Renderer
import com.risha.studio.engine.obj
import java.io.ByteArrayOutputStream
import java.io.File
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin

/** ملصقات تيليجرام: 512 بكسل بخلفية شفافة. الثابت WebP، والمتحرك WebM بترميز VP9 وشفافية: 3 ثواني و256 كيلوبايت بالكثير. */
object Sticker {
    const val SIDE = 512
    const val MAX_BYTES = 256 * 1024
    const val MAX_SECONDS = 3f

    /** نسخة بيها الشخصية بس. إذا المشهد ما بيه عظام نرجع المشهد كله (بدون لون الخلفية). */
    private fun <R> alone(p: Project, who: String?, block: (Project) -> R): R {
        if (p.summary.bones.isEmpty()) return block(p)
        val (q, _) = Project.openBytes(p.saveBytes(), null)
        try { q.call("isolate", if (who == null) obj() else obj("who" to who)); return block(q) } finally { q.close() }
    }

    /** الصور مقصوصة على الشخصية (نفس القص لكل الإطارات) وأكبر جهة 512، وبحافة بيضة إذا مطلوبة. */
    fun frames(p: Project, at: List<Float>, border: Boolean, who: String?): List<Bitmap> = alone(p, who) { q ->
        val s = q.summary; val r = Renderer()
        // أول شي نعرف حدود الرسم بكل الإطارات بصورة صغيرة
        val k0 = (256f / maxOf(s.width, s.height)).coerceAtMost(1f)
        val box = Rect(Int.MAX_VALUE, Int.MAX_VALUE, -1, -1)
        at.forEach { f ->
            val b = r.renderFrame(q, f, k0, true); val px = IntArray(b.width * b.height); b.getPixels(px, 0, b.width, 0, 0, b.width, b.height)
            for (i in px.indices) if (px[i] ushr 24 > 8) { val x = i % b.width; val y = i / b.width; if (x < box.left) box.left = x; if (x > box.right) box.right = x; if (y < box.top) box.top = y; if (y > box.bottom) box.bottom = y }
            b.recycle()
        }
        if (box.right < 0) throw IllegalStateException("ماكو رسم يطلع ملصق بهالإطار")
        val x0 = (box.left - 1) / k0; val y0 = (box.top - 1) / k0
        val bw = (box.right - box.left + 3) / k0; val bh = (box.bottom - box.top + 3) / k0
        val pad = if (border) 9f else 1f
        val k = (SIDE - 2 * pad) / maxOf(bw, bh)
        fun even(v: Float) = ((v / 2).roundToInt() * 2).coerceIn(2, SIDE)
        val w = if (bw >= bh) SIDE else even(bw * k + 2 * pad); val h = if (bh >= bw) SIDE else even(bh * k + 2 * pad)
        at.map { f ->
            val b = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888); val c = Canvas(b)
            c.translate((w - bw * k) / 2 - x0 * k, (h - bh * k) / 2 - y0 * k); c.scale(k, k)
            r.draw(c, q.drawList(f), q::bitmap)
            if (border) outline(b, 6f) else b
        }
    }

    private fun outline(b: Bitmap, r: Float): Bitmap {
        val out = Bitmap.createBitmap(b.width, b.height, Bitmap.Config.ARGB_8888); val c = Canvas(out)
        val white = Paint().apply { colorFilter = PorterDuffColorFilter(-1, PorterDuff.Mode.SRC_IN) }
        for (i in 0 until 20) { val a = i * Math.PI.toFloat() / 10; c.drawBitmap(b, r * cos(a), r * sin(a), white) }
        c.drawBitmap(b, 0f, 0f, null); b.recycle()
        return out
    }

    fun still(p: Project, frame: Float, border: Boolean, who: String?, file: File) {
        val b = frames(p, listOf(frame), border, who)[0]
        val lossless = ByteArrayOutputStream().also { @Suppress("DEPRECATION") b.compress(if (android.os.Build.VERSION.SDK_INT >= 30) Bitmap.CompressFormat.WEBP_LOSSLESS else Bitmap.CompressFormat.WEBP, 100, it) }
        var data = lossless.toByteArray(); var q = 95
        // حد تيليجرام للثابت 512 كيلوبايت
        while (data.size > 512 * 1024 && q > 20) { data = ByteArrayOutputStream().also { @Suppress("DEPRECATION") b.compress(if (android.os.Build.VERSION.SDK_INT >= 30) Bitmap.CompressFormat.WEBP_LOSSY else Bitmap.CompressFormat.WEBP, q, it) }.toByteArray(); q -= 15 }
        file.writeBytes(data); b.recycle()
    }

    /** يرجع ملاحظة عن المدة والحجم. */
    fun video(p: Project, start: Int, border: Boolean, who: String?, file: File, progress: (Float) -> Unit): String {
        val s = p.summary
        val fps = minOf(s.fps, 30)
        val secs = ((s.frames - start) / s.fps.toFloat()).coerceIn(1f / fps, MAX_SECONDS - 0.04f)
        val n = (secs * fps).toInt().coerceAtLeast(1)
        val shots = frames(p, List(n) { (start + it * s.fps / fps.toFloat()).coerceAtMost(s.frames - 1f) }, border, who); progress(0.4f)
        try {
            var budget = MAX_BYTES * 0.86f; var data = ByteArray(0)
            for (round in 0 until 5) {
                val bits = budget * 8 / (n / fps.toFloat())
                val color = encode(shots, fps, (bits * 0.78f).toInt(), false) { progress(0.4f + 0.35f * it) }
                val alpha = encode(shots, fps, (bits * 0.22f).toInt(), true) { progress(0.75f + 0.2f * it) }
                data = WebmAlpha.mux(shots[0].width, shots[0].height, fps, color, alpha)
                if (data.size <= MAX_BYTES) break
                budget *= MAX_BYTES * 0.85f / data.size
            }
            if (data.size > MAX_BYTES) throw IllegalStateException("الملصق طلع أكبر من 256 كيلوبايت. قصّر الحركة أو اختار إطار أبسط")
            file.writeBytes(data)
            return "ملصق ${"%.1f".format(java.util.Locale.US, n / fps.toFloat())} ثانية، ${data.size / 1024} كيلوبايت. بتيليجرام: افتح بوت ‎@Stickers‎ واكتب ‎/newvideo‎ وارسله كملف."
        } finally { shots.forEach { it.recycle() } }
    }

    fun canVideo(): Boolean = runCatching { vp9(512, 512) != null }.getOrDefault(false)
    private fun vp9(w: Int, h: Int): String? = MediaCodecList(MediaCodecList.REGULAR_CODECS).findEncoderForFormat(MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_VP9, w, h))

    private fun encode(shots: List<Bitmap>, fps: Int, bits: Int, alpha: Boolean, progress: (Float) -> Unit): List<WebmAlpha.Packet> {
        val w = shots[0].width; val h = shots[0].height
        val name = vp9(w, h) ?: throw IllegalStateException("جهازك ما بيه مرمّز VP9 للملصق المتحرك. استخدم الملصق الثابت")
        val codec = MediaCodec.createByCodecName(name); val out = ArrayList<WebmAlpha.Packet>(); val info = MediaCodec.BufferInfo()
        try {
            codec.configure(MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_VP9, w, h).apply {
                setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420Flexible)
                setInteger(MediaFormat.KEY_BIT_RATE, bits.coerceAtLeast(20_000)); setInteger(MediaFormat.KEY_FRAME_RATE, fps); setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 10)
            }, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
            codec.start()
            var fed = 0; val quiet = System.nanoTime() + 60_000_000_000L
            while (true) {
                check(System.nanoTime() < quiet) { "مرمّز الملصق توقف عن الاستجابة" }
                if (fed <= shots.size) { val i = codec.dequeueInputBuffer(5_000); if (i >= 0) {
                    val t = fed * 1_000_000L / fps
                    if (fed == shots.size) codec.queueInputBuffer(i, 0, 0, t, MediaCodec.BUFFER_FLAG_END_OF_STREAM)
                    else {
                        val (y, u, v) = planes(shots[fed], alpha); val img = codec.getInputImage(i) ?: error("مرمّز الملصق ما يعطي صورة")
                        img.planes.forEachIndexed { k, pl -> val pw = if (k == 0) w else w / 2; val ph = if (k == 0) h else h / 2; val src = arrayOf(y, u, v)[k]; val b = pl.buffer; val at = b.position()
                            for (r in 0 until ph) for (x in 0 until pw) b.put(at + r * pl.rowStride + x * pl.pixelStride, src[r * pw + x]) }
                        codec.queueInputBuffer(i, 0, w * h * 3 / 2, t, 0); progress((fed + 1f) / shots.size)
                    }
                    fed++
                } }
                val o = codec.dequeueOutputBuffer(info, 5_000)
                if (o >= 0) {
                    if (info.size > 0 && info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG == 0) {
                        val b = codec.getOutputBuffer(o)!!; val d = ByteArray(info.size); b.position(info.offset); b.get(d)
                        out += WebmAlpha.Packet(d, info.flags and MediaCodec.BUFFER_FLAG_KEY_FRAME != 0)
                    }
                    codec.releaseOutputBuffer(o, false)
                    if (info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0) break
                }
            }
        } finally { runCatching { codec.stop() }; codec.release() }
        check(out.size == shots.size) { "المرمّز طلّع ${out.size} إطار بدل ${shots.size}" }
        return out
    }

    /** ألوان BT.601، أو قناة الشفافية بمكان الإضاءة. */
    fun planes(b: Bitmap, alpha: Boolean): Triple<ByteArray, ByteArray, ByteArray> {
        val w = b.width; val h = b.height; val px = IntArray(w * h); b.getPixels(px, 0, w, 0, 0, w, h)
        val y = ByteArray(w * h); val u = ByteArray(w * h / 4); val v = ByteArray(w * h / 4)
        if (alpha) { for (i in px.indices) y[i] = (px[i] ushr 24).toByte(); u.fill(-128); v.fill(-128); return Triple(y, u, v) }
        for (i in px.indices) { val c = px[i]; y[i] = (((66 * (c shr 16 and 255) + 129 * (c shr 8 and 255) + 25 * (c and 255) + 128) shr 8) + 16).toByte() }
        for (j in 0 until h / 2) for (x in 0 until w / 2) {
            var r = 0; var g = 0; var bl = 0; var m = 0
            // معدل موزون بالشفافية: الحافة ما تاخذ لون أسود من الفراغ
            for (q in 0..3) { val c = px[(j * 2 + q / 2) * w + x * 2 + q % 2]; val a = (c ushr 24) + 1; r += (c shr 16 and 255) * a; g += (c shr 8 and 255) * a; bl += (c and 255) * a; m += a }
            r /= m; g /= m; bl /= m; val i = j * (w / 2) + x
            u[i] = (((-38 * r - 74 * g + 112 * bl + 128) shr 8) + 128).toByte(); v[i] = (((112 * r - 94 * g - 18 * bl + 128) shr 8) + 128).toByte()
        }
        return Triple(y, u, v)
    }
}

/** كاتب WebM صغير: فيديو VP9 وقناة شفافية (BlockAdditional). MediaMuxer مال أندرويد ما يعرف يكتب الشفافية. */
object WebmAlpha {
    class Packet(val data: ByteArray, val key: Boolean)

    private fun num(v: Long): ByteArray { var n = 1; while (n < 8 && v ushr (8 * n) != 0L) n++; return ByteArray(n) { (v ushr (8 * (n - 1 - it))).toByte() } }
    private fun el(id: Long, body: ByteArray): ByteArray {
        val size = ByteArray(8) { if (it == 0) 1 else (body.size.toLong() ushr (8 * (7 - it))).toByte() }
        return num(id) + size + body
    }
    private fun el(id: Long, v: Long) = el(id, num(v))
    private fun el(id: Long, s: String) = el(id, s.toByteArray())
    private fun join(vararg p: ByteArray): ByteArray { val o = ByteArrayOutputStream(p.sumOf { it.size }); p.forEach { o.write(it) }; return o.toByteArray() }

    fun mux(w: Int, h: Int, fps: Int, color: List<Packet>, alpha: List<Packet>): ByteArray {
        val head = el(0x1A45DFA3, join(el(0x4286, 1), el(0x42F7, 1), el(0x42F2, 4), el(0x42F3, 8), el(0x4282, "webm"), el(0x4287, 4), el(0x4285, 2)))
        val ms = color.size * 1000.0 / fps
        val info = el(0x1549A966, join(el(0x2AD7B1, 1_000_000), el(0x4D80, "Risha"), el(0x5741, "Risha"), el(0x4489, java.nio.ByteBuffer.allocate(8).putDouble(ms).array())))
        val video = el(0xE0, join(el(0xB0, w.toLong()), el(0xBA, h.toLong()), el(0x53C0, 1)))
        val track = el(0xAE, join(el(0xD7, 1), el(0x73C5, 1), el(0x83, 1), el(0x9C, 0), el(0x86, "V_VP9"), el(0x23E383, 1_000_000_000L / fps), el(0x55EE, 1), video))
        val blocks = ByteArrayOutputStream(); blocks.write(el(0xE7, 0))
        fun at(i: Int) = i * 1000L / fps
        color.forEachIndexed { i, c ->
            val t = at(i).toInt()
            val block = el(0xA1, join(byteArrayOf(0x81.toByte(), (t shr 8).toByte(), t.toByte(), 0), c.data))
            val more = el(0x75A1, el(0xA6, join(el(0xEE, 1), el(0xA5, alpha[i].data))))
            val back = if (c.key && alpha[i].key) ByteArray(0) else el(0xFB, java.nio.ByteBuffer.allocate(8).putLong(at(i - 1) - at(i)).array())
            blocks.write(el(0xA0, join(block, more, el(0x9B, at(i + 1) - at(i)), back)))
        }
        return head + el(0x18538067, join(info, el(0x1654AE6B, track), el(0x1F43B675, blocks.toByteArray())))
    }
}
