package com.risha.studio.home

import android.content.ContentValues
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import com.risha.studio.engine.Project
import com.risha.studio.engine.Renderer
import com.risha.studio.export.AudioMix
import com.risha.studio.export.Mp4Writer
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/** عنصر بالمونتاج: مشهد من مشروع (بمدى إطارات) أو بطاقة عنوان. الانتقال يصير ببداية العنصر. */
data class MontageItem(
    val kind: String,                 // "scene" أو "card"
    val path: String = "",            // ملف المشروع للمشهد
    val title: String = "",
    val from: Int = 0, val to: Int = -1,   // -1 = لآخر المشهد
    val frames: Int = 0, val fps: Int = 24, // معلومات المشروع وقت الإضافة
    val transition: String = "cut",  // cut | fade | dissolve | wipe
    val transFrames: Int = 12,
    val caption: String = "",
    val seconds: Float = 2f,          // طول بطاقة العنوان
    val bg: Int = 0xFF2B2333.toInt(),
) {
    fun toJson(): JSONObject = JSONObject().put("kind", kind).put("path", path).put("title", title).put("from", from).put("to", to)
        .put("frames", frames).put("fps", fps).put("transition", transition).put("transFrames", transFrames).put("caption", caption)
        .put("seconds", seconds.toDouble()).put("bg", bg)

    /** عدد إطارات العنصر بسرعة المونتاج. */
    fun outFrames(outFps: Int): Int = if (kind == "card") (seconds * outFps).toInt().coerceAtLeast(1) else {
        val last = if (to < 0) frames - 1 else to.coerceAtMost(frames - 1)
        ((last - from + 1).coerceAtLeast(1) * outFps.toLong() / fps.coerceAtLeast(1)).toInt().coerceAtLeast(1)
    }

    companion object {
        fun fromJson(o: JSONObject) = MontageItem(o.optString("kind", "scene"), o.optString("path"), o.optString("title"), o.optInt("from"), o.optInt("to", -1),
            o.optInt("frames"), o.optInt("fps", 24), o.optString("transition", "cut"), o.optInt("transFrames", 12), o.optString("caption"),
            o.optDouble("seconds", 2.0).toFloat(), o.optInt("bg", 0xFF2B2333.toInt()))
    }
}

data class Montage(val name: String, val items: List<MontageItem>, val width: Int = 1280, val height: Int = 720, val fps: Int = 24,
                   val music: String? = null, val musicVolume: Float = 0.6f) {
    fun toJson(): JSONObject = JSONObject().put("name", name).put("items", JSONArray(items.map { it.toJson() })).put("width", width).put("height", height)
        .put("fps", fps).put("music", music ?: JSONObject.NULL).put("musicVolume", musicVolume.toDouble())
    fun totalFrames() = items.sumOf { it.outFrames(fps) }

    companion object {
        fun fromJson(o: JSONObject) = Montage(o.optString("name", "فيلم"), o.optJSONArray("items")?.let { a -> (0 until a.length()).map { MontageItem.fromJson(a.getJSONObject(it)) } } ?: emptyList(),
            o.optInt("width", 1280), o.optInt("height", 720), o.optInt("fps", 24), o.optString("music").takeIf { it.isNotBlank() && it != "null" }, o.optDouble("musicVolume", 0.6).toFloat())
        fun dir(ctx: Context) = File(ctx.filesDir, "montages").apply { mkdirs() }
        fun load(ctx: Context): Montage = runCatching { fromJson(JSONObject(File(dir(ctx), "current.json").readText())) }.getOrDefault(Montage("فيلمي", emptyList()))
        fun save(ctx: Context, m: Montage) { val f = File(dir(ctx), "current.json"); val t = File(dir(ctx), "current.tmp"); t.writeText(m.toJson().toString()); t.renameTo(f) }
    }
}

/** يجمع المونتاج بفيلم واحد: صورة + صوت المشاهد + موسيقى، مع الانتقالات والنصوص. */
object MontageExport {
    @Volatile var lastNote: String? = null

    fun export(ctx: Context, m: Montage, progress: (Float) -> Unit): File {
        require(m.items.isNotEmpty()) { "المونتاج فارغ: ضيف مشهد أو بطاقة" }
        val (W, H) = com.risha.studio.export.Exporter.fitEncoder(m.width / 2 * 2, m.height / 2 * 2)
        lastNote = if (W < m.width / 2 * 2) "جهازك ما يدعم ${m.width}×${m.height} بالفيديو، فطلع بأعلى دقة يقدر عليها: ${W}×$H" else null
        val total = m.totalFrames()
        val out = File(ctx.cacheDir, "share").apply { mkdirs() }.resolve("${m.name.ifBlank { "فيلم" }}.mp4")
        val writer = Mp4Writer(out, W, H, m.fps, bitrate = (W.toLong() * H * m.fps * 3 / 10).toInt().coerceIn(4_000_000, 80_000_000))
        val r = Renderer()
        try {
            writer.setAudio(buildAudio(ctx, m, total), AudioMix.RATE)
            writer.start()
            val frame = Bitmap.createBitmap(W, H, Bitmap.Config.ARGB_8888)
            val c = Canvas(frame)
            var prevLast: Bitmap? = null
            var done = 0
            for ((ii, it) in m.items.withIndex()) {
                val n = it.outFrames(m.fps)
                val next = m.items.getOrNull(ii + 1)
                val tIn = it.transFrames.coerceIn(1, maxOf(1, n / 2))
                val tOutNext = next?.takeIf { x -> x.transition == "fade" }?.transFrames?.coerceIn(1, maxOf(1, n / 2)) ?: 0
                var proj: Project? = null
                try {
                    if (it.kind == "scene") proj = Project.open(File(it.path)).first
                    for (j in 0 until n) {
                        c.drawColor(Color.BLACK)
                        if (proj != null) {
                            val pf = it.from + j * it.fps.toFloat() / m.fps
                            // نرسم المشهد بالدقة النهائية مباشرة (فكتور) حتى الخطوط تبقى حادة
                            val ps = proj.summary
                            val fit = minOf(W.toFloat() / ps.width, H.toFloat() / ps.height)
                            val b = r.renderFrame(proj, pf.coerceAtMost((it.frames - 1).toFloat()), fit)
                            val k = minOf(W.toFloat() / b.width, H.toFloat() / b.height)
                            val dw = b.width * k; val dh = b.height * k
                            c.drawBitmap(b, null, RectF((W - dw) / 2, (H - dh) / 2, (W + dw) / 2, (H + dh) / 2), Paint(Paint.FILTER_BITMAP_FLAG))
                            b.recycle()
                        } else drawCard(c, W, H, it)
                        if (it.caption.isNotBlank()) drawCaption(c, W, H, it.caption)
                        // انتقال الدخول
                        val t = (j + 1f) / tIn
                        if (j < tIn && ii > 0) when (it.transition) {
                            "fade" -> c.drawColor(Color.argb(((1 - t) * 255).toInt(), 0, 0, 0))
                            "dissolve" -> prevLast?.let { p -> c.drawBitmap(p, 0f, 0f, Paint().apply { alpha = ((1 - t) * 255).toInt() }) }
                            "wipe" -> prevLast?.let { p -> val x = (W * (1 - t)).toInt(); c.drawBitmap(p, Rect(0, 0, x, H), Rect(0, 0, x, H), null) }
                        }
                        // خروج ظلام قبل مشهد يبدي بـ«تلاشي»
                        if (tOutNext > 0 && j >= n - tOutNext) c.drawColor(Color.argb(((j - (n - tOutNext) + 1f) / tOutNext * 255).toInt().coerceIn(0, 255), 0, 0, 0))
                        com.risha.studio.export.Exporter.watermark(ctx, frame)
                        writer.frame(frame)
                        if (j == n - 1) { prevLast?.recycle(); prevLast = frame.copy(Bitmap.Config.ARGB_8888, false) }
                        done++; progress(done / total.toFloat())
                    }
                } finally { proj?.close() }
            }
            prevLast?.recycle(); frame.recycle()
            writer.finish()
        } finally { writer.release() }
        return out
    }

    private fun buildAudio(ctx: Context, m: Montage, total: Int): ShortArray {
        val rate = AudioMix.RATE
        val acc = FloatArray((total.toLong() * rate / m.fps).toInt())
        var off = 0
        for (it in m.items) {
            val n = it.outFrames(m.fps)
            val len = (n.toLong() * rate / m.fps).toInt()
            if (it.kind == "scene") runCatching {
                val p = Project.open(File(it.path)).first
                try {
                    AudioMix.mix(ctx, p)?.let { pcm ->
                        val start = (it.from.toLong() * rate / it.fps.coerceAtLeast(1)).toInt()
                        for (k in 0 until len) { val s = start + k; if (s < pcm.size && off + k < acc.size) acc[off + k] += pcm[s].toFloat() }
                    }
                } finally { p.close() }
            }
            off += len
        }
        m.music?.let { path -> runCatching {
            val mus = AudioMix.decode(File(path))
            if (mus.isNotEmpty()) for (k in acc.indices) acc[k] += mus[k % mus.size] * m.musicVolume
            // الموسيقى تختفي تدريجياً بآخر ثانيتين
            val fade = minOf(acc.size, rate * 2)
            if (mus.isNotEmpty()) for (k in 0 until fade) { val i = acc.size - fade + k; acc[i] -= mus[i % mus.size] * m.musicVolume * (k / fade.toFloat()) }
        } }
        return ShortArray(acc.size) { acc[it].toInt().coerceIn(-32768, 32767).toShort() }
    }

    private fun drawCard(c: Canvas, W: Int, H: Int, it: MontageItem) {
        c.drawColor(it.bg)
        val tp = TextPaint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.WHITE; textSize = H / 11f; isFakeBoldText = true }
        layoutText(c, it.title.ifBlank { " " }, tp, W, H / 2f, (W * 0.85f).toInt())
    }

    private fun drawCaption(c: Canvas, W: Int, H: Int, text: String) {
        val tp = TextPaint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.WHITE; textSize = H / 22f; setShadowLayer(6f, 0f, 2f, Color.BLACK) }
        val l = StaticLayout.Builder.obtain(text, 0, text.length, tp, (W * 0.9f).toInt()).setAlignment(Layout.Alignment.ALIGN_CENTER).build()
        val y = H - l.height - H * 0.06f
        c.drawRect(0f, y - H * 0.02f, W.toFloat(), y + l.height + H * 0.02f, Paint().apply { color = Color.argb(110, 0, 0, 0) })
        c.save(); c.translate((W - W * 0.9f) / 2f, y); l.draw(c); c.restore()
    }

    private fun layoutText(c: Canvas, text: String, tp: TextPaint, W: Int, cy: Float, width: Int) {
        val l = StaticLayout.Builder.obtain(text, 0, text.length, tp, width).setAlignment(Layout.Alignment.ALIGN_CENTER).build()
        c.save(); c.translate((W - width) / 2f, cy - l.height / 2f); l.draw(c); c.restore()
    }

    /** ينسخ الفيلم للمعرض (أفلام/Risha). */
    fun publish(ctx: Context, file: File): android.net.Uri? {
        if (Build.VERSION.SDK_INT < 29) return null
        val cv = ContentValues().apply {
            put(MediaStore.MediaColumns.DISPLAY_NAME, file.name); put(MediaStore.MediaColumns.MIME_TYPE, "video/mp4")
            put(MediaStore.MediaColumns.RELATIVE_PATH, "${Environment.DIRECTORY_MOVIES}/Risha"); put(MediaStore.MediaColumns.IS_PENDING, 1)
        }
        val cr = ctx.contentResolver
        val uri = cr.insert(MediaStore.Video.Media.EXTERNAL_CONTENT_URI, cv) ?: return null
        cr.openOutputStream(uri)!!.use { o -> file.inputStream().use { it.copyTo(o) } }
        cv.clear(); cv.put(MediaStore.MediaColumns.IS_PENDING, 0); cr.update(uri, cv, null, null)
        return uri
    }
}
