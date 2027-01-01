package com.risha.studio.film

import android.content.Context
import android.graphics.*
import android.net.Uri
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import androidx.core.content.res.ResourcesCompat
import com.risha.studio.R
import com.risha.studio.engine.Project
import com.risha.studio.engine.Renderer
import com.risha.studio.export.AudioMix
import com.risha.studio.export.Exporter
import com.risha.studio.export.Mp4Writer
import java.io.File
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin

/** يرسم إطار من الفيلم: نفس الدالة للمعاينة وللتصدير، فالي تشوفه هو الي يطلع. */
class FilmRender(private val ctx: Context) : AutoCloseable {
    private class Scene(val p: Project, val hidden: MutableMap<List<Long>, LongArray> = HashMap())
    private val scenes = object : LinkedHashMap<String, Scene>(8, 0.75f, true) { override fun removeEldestEntry(e: MutableMap.MutableEntry<String, Scene>): Boolean { if (size > 6) { e.value.p.close(); return true }; return false } }
    private val videos = HashMap<String, VideoReader>()
    private val pics = object : android.util.LruCache<String, Bitmap>(64 * 1024) { override fun sizeOf(k: String, v: Bitmap) = v.byteCount / 1024 }
    private val bad = HashSet<String>()
    private val r = Renderer(); private val fonts = HashMap<String, Typeface>()
    private var closed = false

    private fun <T> safe(path: String, f: () -> T): T? = if (path in bad) null else try { f() } catch (e: Exception) { bad += path; null }
    private fun scene(p: String) = scenes[p] ?: safe(p) { Scene(Project.open(File(p)).first).also { scenes[p] = it } }
    private fun video(p: String) = videos[p] ?: safe(p) { VideoReader(ctx, p).also { videos[p] = it } }
    private fun picture(p: String): Bitmap? = pics.get(p) ?: safe(p) { decode(ctx, p, 2560)!!.also { pics.put(p, it) } }
    val missing: Set<String> get() = bad
    fun font(k: String): Typeface = fonts.getOrPut(k) { runCatching { ResourcesCompat.getFont(ctx, if (k == "plex") R.font.plex_bold else if (k == "cairo") R.font.cairo else R.font.lalezar)!! }.getOrDefault(Typeface.DEFAULT_BOLD) }

    @Synchronized fun draw(c: Canvas, film: Film, f: Float, w: Int, h: Int) {
        if (closed) return
        c.drawColor(film.back)
        for (t in film.tracks) { if (t.audio || t.off) continue
            val cl = t.at(f.toInt()) ?: continue; val j = f - cl.start; val n = cl.transLen.coerceIn(1, max(1, cl.len))
            if (cl.trans == "cut" || j >= n) { clip(c, film, cl, f, w, h, 1f); continue }
            transition(c, film, film.before(cl), cl, f, w, h, Chan.ease("smooth", ((j + 0.5f) / n).coerceIn(0f, 1f)))
        }
    }

    private fun transition(c: Canvas, film: Film, p: Clip?, n: Clip, f: Float, w: Int, h: Int, t: Float) {
        val W = w.toFloat(); val H = h.toFloat()
        fun a(alpha: Float = 1f) { if (p != null) clip(c, film, p, f, w, h, alpha) }
        fun b(alpha: Float = 1f) = clip(c, film, n, f, w, h, alpha)
        fun with(m: Canvas.() -> Unit, d: () -> Unit) { val s = c.save(); c.m(); d(); c.restoreToCount(s) }
        when (n.trans) {
            "fade" -> if (t < 0.5f) a(1 - 2 * t) else b(2 * t - 1)
            "wipe" -> { a(); with({ clipRect(W * (1 - t), 0f, W, H) }) { b() } }
            "slide" -> { with({ translate(W * t, 0f) }) { a() }; with({ translate(W * (t - 1), 0f) }) { b() } }
            "push" -> { with({ translate(0f, -H * t) }) { a() }; with({ translate(0f, H * (1 - t)) }) { b() } }
            "zoom" -> { with({ val k = 1 + t * 1.4f; scale(k, k, W / 2, H / 2) }) { a(1 - t) }; with({ val k = 0.55f + 0.45f * t; scale(k, k, W / 2, H / 2) }) { b(t) } }
            "spin" -> { if (t < 0.5f) with({ rotate(t * 60, W / 2, H / 2); val k = 1 - t * 0.8f; scale(k, k, W / 2, H / 2) }) { a(1 - t * 0.6f) } else with({ rotate((t - 1) * 60, W / 2, H / 2); val k = 0.6f + (t - 0.5f) * 0.8f; scale(k, k, W / 2, H / 2) }) { b(0.4f + (t - 0.5f) * 1.2f) } }
            "iris" -> { a(); with({ clipPath(Path().apply { addCircle(W / 2, H / 2, hypot(W, H) / 2 * t, Path.Direction.CW) }) }) { b() } }
            // ريشة تمسح الشاشة: حافة منحنية تمر من اليمين لليسار
            "feather" -> { a(); val x = W * 1.35f * (1 - t) - W * 0.25f; val e = Path().apply { moveTo(W + 1, 0f); lineTo(x + W * 0.22f, 0f); cubicTo(x - W * 0.08f, H * 0.28f, x + W * 0.02f, H * 0.7f, x + W * 0.28f, H); lineTo(W + 1, H); close() }
                with({ clipPath(e) }) { b() } }
            else -> { a(); b(t) }
        }
    }

    private val paint = Paint(Paint.FILTER_BITMAP_FLAG or Paint.ANTI_ALIAS_FLAG)
    private fun clip(c: Canvas, film: Film, cl: Clip, f: Float, w: Int, h: Int, k: Float) {
        val j = (f - cl.start).coerceIn(0f, cl.len.toFloat()); var a = cl.alpha.at(j).coerceIn(0f, 1f) * k
        if (cl.fadeIn > 0 && j < cl.fadeIn) a *= j / cl.fadeIn
        if (cl.fadeOut > 0 && j > cl.len - cl.fadeOut) a *= (cl.len - j) / cl.fadeOut
        if (a <= 0.003f) return
        val W = w.toFloat(); val H = h.toFloat(); val s = c.save()
        c.translate(W / 2 + cl.x.at(j) * W, H / 2 + cl.y.at(j) * H); c.rotate(cl.rot.at(j)); val z = cl.scale.at(j).coerceAtLeast(0.001f); c.scale(if (cl.flip) -z else z, z)
        val grade = matrix(cl.grade); val group = a < 0.997f || cl.blend != "normal" || grade != null
        if (group) { val p = Paint(); p.alpha = (a * 255).toInt(); grade?.let { p.colorFilter = ColorMatrixColorFilter(it) }
            when (cl.blend) { "multiply" -> PorterDuff.Mode.MULTIPLY; "screen" -> PorterDuff.Mode.SCREEN; "add" -> PorterDuff.Mode.ADD; "overlay" -> PorterDuff.Mode.OVERLAY; "darken" -> PorterDuff.Mode.DARKEN; "lighten" -> PorterDuff.Mode.LIGHTEN; else -> null }?.let { p.xfermode = PorterDuffXfermode(it) }
            c.saveLayer(null, p) }
        val src = cl.source(f, film.fps)
        when (cl.kind) {
            "scene" -> scene(cl.path)?.let { sc -> val sm = sc.p.summary; val fit = fit(cl, sm.width.toFloat(), sm.height.toFloat(), W, H); val bw = sm.width * fit; val bh = sm.height * fit
                masked(c, cl, bw, bh, clip = !cl.clear); c.scale(fit, fit); c.translate(-sm.width / 2f, -sm.height / 2f)
                if (!cl.clear) c.drawRect(0f, 0f, sm.width.toFloat(), sm.height.toFloat(), Paint().apply { color = sm.background })
                val fr = min(src * sm.fps, sm.frames - 1f).coerceAtLeast(0f)
                val list = if (cl.clear && cl.hide.isNotEmpty()) sc.p.castList(fr, sc.hidden.getOrPut(cl.hide) { sm.layers.map { it.id }.filter { it !in cl.hide }.toLongArray() }).let { it.copyOfRange(4, it.size) } else sc.p.drawList(fr)
                r.draw(c, list, sc.p::bitmap) } ?: lost(c, W, H)
            "video" -> video(cl.path)?.let { v -> (v.at(src, max(w, h)))?.let { pic(c, cl, it, W, H) } } ?: lost(c, W, H)
            "image" -> picture(cl.path)?.let { pic(c, cl, it, W, H) } ?: lost(c, W, H)
            "color" -> { masked(c, cl, W, H, true); c.drawRect(-W / 2, -H / 2, W / 2, H / 2, Paint().apply { color = cl.color }) }
            "title" -> title(c, cl, j, W, H)
        }
        if (cl.grade.vignette > 0f) c.drawRect(-W, -H, W, H, Paint().apply { shader = RadialGradient(0f, 0f, hypot(W, H) * 0.55f, intArrayOf(0, 0, (cl.grade.vignette * 220).toInt() shl 24), floatArrayOf(0f, 0.55f, 1f), Shader.TileMode.CLAMP); xfermode = PorterDuffXfermode(PorterDuff.Mode.SRC_ATOP) })
        c.restoreToCount(s)
    }
    private fun fit(cl: Clip, sw: Float, sh: Float, W: Float, H: Float) = if (cl.fill) max(W / sw, H / sh) else min(W / sw, H / sh)
    private fun lost(c: Canvas, W: Float, H: Float) { c.drawRect(-W * 0.2f, -H * 0.12f, W * 0.2f, H * 0.12f, Paint().apply { color = 0xFF3A2A30.toInt() }); val p = TextPaint(Paint.ANTI_ALIAS_FLAG).apply { color = -1; textSize = H * 0.05f; textAlign = Paint.Align.CENTER; typeface = font("plex") }; c.drawText(com.risha.studio.ui.tr("الملف مو موجود"), 0f, p.textSize / 3, p) }
    private fun masked(c: Canvas, cl: Clip, bw: Float, bh: Float, clip: Boolean) {
        val b = RectF(-bw / 2, -bh / 2, bw / 2, bh / 2)
        when (cl.mask) { "circle" -> c.clipPath(Path().apply { addCircle(0f, 0f, min(bw, bh) / 2, Path.Direction.CW) }); "round" -> c.clipPath(Path().apply { val q = min(bw, bh) * 0.12f; addRoundRect(b, q, q, Path.Direction.CW) })
            "feather" -> c.clipPath(Path().apply { val q = min(bw, bh) * 0.22f; val z = q * 0.15f; addRoundRect(b, floatArrayOf(q, q, q, q, q, q, z, z), Path.Direction.CW) }); else -> if (clip) c.clipRect(b) }
    }
    private fun pic(c: Canvas, cl: Clip, b0: Bitmap, W: Float, H: Float) {
        val b = if (cl.keyColor != 0) keyed(b0, cl.keyColor, cl.keyTol) else b0
        val k = fit(cl, b.width.toFloat(), b.height.toFloat(), W, H); val bw = b.width * k; val bh = b.height * k
        val s = c.save(); masked(c, cl, bw, bh, false); c.drawBitmap(b, null, RectF(-bw / 2, -bh / 2, bw / 2, bh / 2), paint); c.restoreToCount(s)
    }
    private var kpx = IntArray(0); private var kbmp: Bitmap? = null
    /** يشيل لون (كروما): المسافة باللون بس مو بالإضاءة، والحافة ناعمة وينظف انعكاس اللون عن الأطراف. */
    private fun keyed(b: Bitmap, key: Int, tol: Float): Bitmap {
        val n = b.width * b.height; if (kpx.size < n) kpx = IntArray(n); b.getPixels(kpx, 0, b.width, 0, 0, b.width, b.height)
        val out = kbmp?.takeIf { it.width == b.width && it.height == b.height } ?: Bitmap.createBitmap(b.width, b.height, Bitmap.Config.ARGB_8888).also { kbmp = it }
        key(kpx, n, key, tol); out.setPixels(kpx, 0, b.width, 0, 0, b.width, b.height); return out
    }

    private fun title(c: Canvas, cl: Clip, j: Float, W: Float, H: Float) {
        if (cl.text.isBlank()) return
        val s = cl.style; val sz = s.size * min(W, H) * 1.0f; val maxW = (W * 0.9f).toInt().coerceAtLeast(1)
        val tp = TextPaint(Paint.ANTI_ALIAS_FLAG).apply { textSize = sz; typeface = font(s.font); color = s.color }
        val al = when (s.align) { 0 -> Layout.Alignment.ALIGN_NORMAL; 2 -> Layout.Alignment.ALIGN_OPPOSITE; else -> Layout.Alignment.ALIGN_CENTER }
        // «كلمة كلمة»: ينكشف النص على حدود الكلمات حتى الحروف العربية تبقى موصولة
        val words = cl.text.split(Regex("(?<=\\s)")); val t = (j / 10f).coerceIn(0f, 1f)
        val shown = if (s.anim == "words") words.take((j / 5f).toInt() + 1).joinToString("") else cl.text
        val full = StaticLayout.Builder.obtain(cl.text, 0, cl.text.length, tp, maxW).setAlignment(al).setLineSpacing(0f, 0.96f).build()
        val l = if (shown.length == cl.text.length) full else StaticLayout.Builder.obtain(cl.text, 0, cl.text.length, tp, maxW).setAlignment(al).setLineSpacing(0f, 0.96f).build()
        val tw = (0 until full.lineCount).maxOf { full.getLineWidth(it) }; val th = full.height.toFloat(); val sv = c.save()
        when (s.anim) {
            "pop" -> { val k = 0.4f + 0.6f * Chan.ease("back", t); c.scale(k, k); if (t < 0.4f) c.saveLayerAlpha(null, (t / 0.4f * 255).toInt()) }
            "fade" -> if (t < 1f) c.saveLayerAlpha(null, (t * 255).toInt())
            "rise" -> { c.translate(0f, th * 0.9f * (1 - Chan.ease("smooth", t))); if (t < 1f) c.saveLayerAlpha(null, (t * 255).toInt()) }
            "wipe" -> { val e = Chan.ease("smooth", (j / 16f).coerceIn(0f, 1f)); c.clipRect(tw / 2 + sz - (tw + 2 * sz) * e, -th, tw / 2 + sz, th) }
            "wave" -> c.translate(0f, sin(j * 0.16f) * sz * 0.12f)
        }
        if (s.box != 0) { val p = sz * 0.36f; val q = sz * 0.4f; c.drawPath(Path().apply { addRoundRect(RectF(-tw / 2 - p, -th / 2 - p * 0.4f, tw / 2 + p, th / 2 + p * 0.4f), floatArrayOf(q, q, q, q, q, q, 6f, 6f), Path.Direction.CW) }, Paint(Paint.ANTI_ALIAS_FLAG).apply { color = s.box }) }
        if (s.anim == "words" && shown.length < cl.text.length) c.clipPath(Path().apply { l.getSelectionPath(0, shown.length, this); offset(-maxW / 2f, -th / 2) })
        c.translate(-maxW / 2f, -th / 2)
        if (s.strokeW > 0f && s.stroke != 0) { tp.style = Paint.Style.STROKE; tp.strokeWidth = sz * s.strokeW; tp.strokeJoin = Paint.Join.ROUND; tp.color = s.stroke; l.draw(c) }
        tp.style = Paint.Style.FILL; tp.color = s.color; if (s.shadow) tp.setShadowLayer(sz * 0.07f, 0f, sz * 0.045f, 0x88000000.toInt()); l.draw(c)
        c.restoreToCount(sv)
    }

    @Synchronized fun forget(path: String) { bad -= path; scenes.remove(path)?.p?.close(); videos.remove(path)?.close(); pics.remove(path) }
    @Synchronized override fun close() { closed = true; scenes.values.forEach { it.p.close() }; scenes.clear(); videos.values.forEach { it.close() }; videos.clear(); pics.evictAll() }

    companion object {
        fun decode(ctx: Context, path: String, side: Int): Bitmap? {
            fun open() = if (path.startsWith("content:")) ctx.contentResolver.openInputStream(Uri.parse(path))!! else File(path).inputStream()
            val o = BitmapFactory.Options().apply { inJustDecodeBounds = true }; open().use { BitmapFactory.decodeStream(it, null, o) }
            var k = 1; while (max(o.outWidth, o.outHeight) / (k * 2) >= side) k *= 2
            return open().use { BitmapFactory.decodeStream(it, null, BitmapFactory.Options().apply { inSampleSize = k }) }
        }
        fun key(p: IntArray, n: Int, key: Int, tol: Float) {
            val kr = key shr 16 and 255; val kg = key shr 8 and 255; val kb = key and 255
            val ku = -0.169f * kr - 0.331f * kg + 0.5f * kb; val kv = 0.5f * kr - 0.419f * kg - 0.081f * kb; val a0 = tol * 120f; val a1 = a0 * 1.6f + 6f; val km = max(1f, hypot(ku, kv))
            for (i in 0 until n) { val c = p[i]; val r = c shr 16 and 255; val g = c shr 8 and 255; val b = c and 255
                val u = -0.169f * r - 0.331f * g + 0.5f * b; val v = 0.5f * r - 0.419f * g - 0.081f * b; val d = hypot(u - ku, v - kv)
                if (d >= a1) { val m = (u * ku + v * kv) / km; if (m <= 0f || d > a1 * 1.8f) continue
                    val q = m * 0.6f * (1 - (d - a1) / (a1 * 0.8f)); val nu = u - ku / km * q; val nv = v - kv / km * q; val y = 0.299f * r + 0.587f * g + 0.114f * b
                    p[i] = (c and -0x1000000) or ((y + 1.402f * nv).toInt().coerceIn(0, 255) shl 16) or ((y - 0.344f * nu - 0.714f * nv).toInt().coerceIn(0, 255) shl 8) or (y + 1.772f * nu).toInt().coerceIn(0, 255); continue }
                val a = ((d - a0) / (a1 - a0)).coerceIn(0f, 1f); val y = 0.299f * r + 0.587f * g + 0.114f * b
                // بمنطقة الحافة ناخذ الإضاءة بدون لون الخلفية
                p[i] = ((a * (c ushr 24)).toInt() shl 24) or ((y).toInt().coerceIn(0, 255) * 0x010101)
            }
        }
        fun matrix(g: Grade): ColorMatrix? {
            if (g.copy(vignette = 0f).plain) return null
            val m = ColorMatrix(); if (g.sat != 0f) m.postConcat(ColorMatrix().apply { setSaturation(if (g.sat < 0) 1 + g.sat else 1 + g.sat * 1.5f) })
            if (g.hue != 0f) { val a = g.hue * PI.toFloat(); val c = cos(a); val s = sin(a); val lr = 0.213f; val lg = 0.715f; val lb = 0.072f
                m.postConcat(ColorMatrix(floatArrayOf(lr + c * (1 - lr) - s * lr, lg - c * lg - s * lg, lb - c * lb + s * (1 - lb), 0f, 0f, lr - c * lr + s * 0.143f, lg + c * (1 - lg) + s * 0.140f, lb - c * lb - s * 0.283f, 0f, 0f, lr - c * lr - s * (1 - lr), lg - c * lg + s * lg, lb + c * (1 - lb) + s * lb, 0f, 0f, 0f, 0f, 0f, 1f, 0f))) }
            val k = if (g.contrast >= 0) 1 + g.contrast else 1 + g.contrast * 0.7f; val o = 127.5f * (1 - k) + g.light * 80f; val fd = 1 - g.fade * 0.25f; val fo = g.fade * 46f
            m.postConcat(ColorMatrix(floatArrayOf(k * fd, 0f, 0f, 0f, (o + g.warm * 26) * fd + fo, 0f, k * fd, 0f, 0f, (o - g.tint * 22) * fd + fo, 0f, 0f, k * fd, 0f, (o - g.warm * 26) * fd + fo, 0f, 0f, 0f, 1f, 0f)))
            return m
        }
    }
}

/** صوت الفيلم: مشاهد وفيديوهات ومقاطع، بمستوى متحرك وتلاشي وسرعة وتنزيل الموسيقى وقت الكلام. */
class FilmAudio(private val ctx: Context) {
    private val pcm = HashMap<String, ShortArray>()
    @Synchronized fun source(c: Clip): ShortArray = pcm.getOrPut(c.path) {
        runCatching { when (c.kind) {
            "scene" -> Project.open(File(c.path)).first.let { p -> try { AudioMix.mix(ctx, p) } finally { p.close() } } ?: ShortArray(0)
            else -> if (c.path.startsWith("content:")) AudioMix.decodePart(ctx, Uri.parse(c.path), 0f, Float.MAX_VALUE) else AudioMix.decode(File(c.path))
        } }.getOrDefault(ShortArray(0)) }
    fun put(path: String, x: ShortArray) { pcm[path] = x }

    fun mix(film: Film): ShortArray {
        val n = (film.len.toLong() * AudioMix.RATE / film.fps).toInt(); val main = FloatArray(n); val low = ArrayList<Clip>()
        for (t in film.tracks) { if (t.off) continue; for (c in t.clips) if (c.sound && c.speed > 0f) { if (c.duck) low += c else lay(film, c, main, null) } }
        if (low.isNotEmpty()) { val g = duck(main); for (c in low) lay(film, c, main, g) }
        // محدد ناعم: العالي ينضغط بدل ما يتقطع
        return ShortArray(n) { val v = main[it] / 32768f; val a = abs(v); ((if (a <= 0.8f) v else (0.8f + 0.2f * (1 - kotlin.math.exp(-(a - 0.8f) / 0.2f))) * (if (v < 0) -1 else 1)) * 32767).toInt().toShort() }
    }
    private fun lay(film: Film, c: Clip, out: FloatArray, g: FloatArray?) {
        val x = source(c); if (x.isEmpty()) return
        val per = AudioMix.RATE / film.fps.toDouble(); val o0 = (c.start * per).toInt(); val n = (c.len * per).toInt(); val i0 = c.inSec * AudioMix.RATE.toDouble(); val span = n * c.speed.toDouble()
        var v0 = 0f; var step = 0f
        for (k in 0 until n) {
            val o = o0 + k; if (o >= out.size) break
            if (k and 255 == 0) { fun vol(q: Int): Float { val f = (q / per).toFloat(); var v = c.volume.at(f); if (c.fadeIn > 0) v *= (f / c.fadeIn).coerceIn(0f, 1f); if (c.fadeOut > 0) v *= ((c.len - f) / c.fadeOut).coerceIn(0f, 1f); return v }; v0 = vol(k); step = (vol(k + 256) - v0) / 256 }
            var p = if (c.reverse) i0 + span - k * c.speed else i0 + k * c.speed.toDouble()
            if (c.loop) p %= x.size.toDouble()
            val a = p.toInt(); if (a < 0 || a >= x.size) continue
            val fr = (p - a).toFloat(); val s = x[a] * (1 - fr) + (if (a + 1 < x.size) x[a + 1] else x[a]) * fr
            out[o] += s * (v0 + step * (k and 255)) * (g?.get(o shr 8) ?: 1f)
        }
    }
    /** غلاف الكلام: الموسيقى تنزل ٧٠٪ بسرعة وترجع على مهل. */
    private fun duck(x: FloatArray): FloatArray { val g = FloatArray((x.size shr 8) + 1); var e = 0f
        for (i in g.indices) { var m = 0f; for (k in (i shl 8) until min(x.size, (i + 1) shl 8)) m = max(m, abs(x[k])); val on = if (m > 900f) 1f else 0f; e += (on - e) * (if (on > e) 0.12f else 0.012f); g[i] = 1 - 0.7f * e }; return g }
}

object FilmExport {
    @Volatile var note: String? = null
    fun export(ctx: Context, film: Film, w: Int, h: Int, progress: (Float) -> Unit, alive: () -> Boolean = { true }): File {
        require(film.len > 0) { "الفيلم فارغ: ضيف مقطع أول" }
        val (W, H) = Exporter.fitEncoder(w / 2 * 2, h / 2 * 2); note = if (W < w / 2 * 2) "جهازك ما يدعم ${w}×$h، فطلع بأعلى دقة يقدر عليها: ${W}×$H" else null
        val out = File(ctx.cacheDir, "share").apply { mkdirs() }.resolve(film.name.replace(Regex("[/\\\\:*?\"<>|]"), " ").trim().ifBlank { "فيلم" } + ".mp4")
        val wr = Mp4Writer(out, W, H, film.fps, bitrate = (W.toLong() * H * film.fps * 3 / 10).toInt().coerceIn(4_000_000, 80_000_000)); val r = FilmRender(ctx)
        val b = Bitmap.createBitmap(W, H, Bitmap.Config.ARGB_8888); val c = Canvas(b)
        try {
            val pcm = FilmAudio(ctx).mix(film); if (pcm.any { it.toInt() != 0 }) wr.setAudio(pcm, AudioMix.RATE); wr.start()
            for (f in 0 until film.len) { check(alive()) { "انلغى التصدير" }; r.draw(c, film, f.toFloat(), W, H); Exporter.watermark(ctx, b); wr.frame(b); progress((f + 1f) / film.len) }
            wr.finish()
        } finally { wr.release(); r.close(); b.recycle() }
        return out
    }
}
