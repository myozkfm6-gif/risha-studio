package com.risha.studio.live

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PorterDuff
import android.graphics.PorterDuffColorFilter
import android.graphics.Shader
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.risha.studio.engine.Project
import com.risha.studio.engine.Renderer
import com.risha.studio.engine.obj
import org.json.JSONObject
import kotlin.math.abs
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/** رسمة الشخصية الأصل بهاللحظة. كل النسخ تنرسم منها، فمستحيل وحدة تتأخر عن الثانية. */
class Sprite(val bmp: Bitmap, val region: FloatArray, val scale: Float, val id: Long)

/**
 * الشخصية الأصل بالنقل الحي: هيكل واحد بالمحرك، ينرسم مرة وحدة بخيط ثاني كلما تغيرت أي عظمة،
 * والنسخ تشترك بنفس الرسمة. عشر نسخ أو مية: نفس شغل المحرك.
 */
class StageMaster(val project: Project, private val frame: () -> Int) {
    @Volatile var layers = LongArray(0); private set
    var body by mutableStateOf<Body?>(null); private set
    var sprite by mutableStateOf<Sprite?>(null); private set
    /** آخر رسمة (للتسجيل من خيطه). */
    @Volatile var latest: Sprite? = null; private set
    var problem by mutableStateOf<String?>(null); private set
    /** بكسل لكل وحدة رسم تحتاجه أقرب نسخة للشاشة. */
    @Volatile var need = 1f
    /** وقت التسجيل ما ننزل الدقة أبد. */
    @Volatile var recording = false
    @Volatile private var closed = false
    private val ui = Handler(Looper.getMainLooper())
    private val lock = Object()
    private var dirty = true
    private var worker: Thread? = null
    private val pool = arrayOfNulls<Bitmap>(5)
    @Volatile private var pinned: Bitmap? = null
    private var prev: Bitmap? = null
    /** الي على الشاشة هسه (الشاشة ممكن تتأخر عن الخيط). */
    @Volatile private var shown: Bitmap? = null
    private var made = 0L
    private var ms = 0f

    /** يختار الشخصية الأصل، ويثبّت رجليها على أرض المسرح. */
    fun pick(who: String?, f: Float) {
        val a = obj("frame" to f); if (who != null) a.put("who", who)
        val r = runCatching { project.query("stage_cast", a) as JSONObject }.onFailure { problem = it.message }.getOrNull() ?: return
        val ids = r.getJSONArray("layers"); val b = r.optJSONArray("bounds")
        if (b == null) { problem = "الشخصية مخفية بهالإطار. روح لإطار تبيّن بيه"; return }
        val v = FloatArray(4) { b.getDouble(it).toFloat() }
        problem = null
        layers = LongArray(ids.length()) { ids.getLong(it) }
        body = Body((v[0] + v[2]) / 2f, v[3], max(1f, v[3] - v[1]), max(1f, v[2] - v[0]))
        kick()
    }

    fun start() { if (worker == null) worker = Thread({ loop() }, "risha-live").apply { isDaemon = true; start() } }
    fun kick() { synchronized(lock) { dirty = true; lock.notifyAll() } }
    /** الكاميرا قربت: نعيد الرسم بس إذا الدقة الحالية ما تكفي (أو زايدة هواي). */
    fun want(k: Float) {
        need = k; val s = latest ?: return
        val best = scaleFor(s.region[2] - s.region[0], s.region[3] - s.region[1])
        if (s.scale < best * 0.8f || s.scale > best * 2.2f) kick()
    }
    fun close() { closed = true; synchronized(lock) { lock.notifyAll() } }
    /** التسجيل يقرا الصورة: ما نكتب فوقها لحد ما يخلص. */
    fun <R> hold(block: (Sprite?) -> R): R { synchronized(pool) { pinned = latest?.bmp }; val s = latest?.takeIf { it.bmp === pinned }; try { return block(s) } finally { pinned = null } }

    /** أكبر من اللازم بشوية، وبحد ما ياكل الذاكرة. */
    private fun scaleFor(w: Float, h: Float) = min(need * 1.1f, min(2048f / max(w, h), kotlin.math.sqrt(MAX_PIXELS / max(1f, w * h)))).coerceAtLeast(0.02f)

    private fun loop() {
        val renderer = Renderer(); var rough = false
        while (!closed) {
            val fresh = synchronized(lock) {
                if (!dirty) lock.wait(if (rough) 140L else 5000L)
                dirty.also { dirty = false }
            }
            if (closed) break
            if (!fresh && !rough) continue
            if (body == null) continue
            runCatching {
                // جهاز بطيء والحركة شغالة: صورة أخف، ومن توگف ترجع كاملة
                val q = if (!fresh || recording || ms < 45f) 1f else (45f / ms).coerceIn(0.4f, 1f)
                val t = SystemClock.elapsedRealtime()
                val s = render(renderer, q) ?: return@runCatching
                val took = (SystemClock.elapsedRealtime() - t).toFloat() / q
                ms = if (ms == 0f) took else ms + (took - ms) * 0.25f
                rough = q < 1f
                prev = latest?.bmp; latest = s
                ui.post { if (!closed) { shown = s.bmp; sprite = s } }
            }.onFailure { rough = false; android.util.Log.w("Risha", "live stage", it) }
        }
    }

    private fun render(renderer: Renderer, q: Float): Sprite? {
        if (!project.isOpen) return null
        val v = project.castList(frame().toFloat(), layers)
        val w = v[2] - v[0]; val h = v[3] - v[1]
        if (w <= 0f || h <= 0f) return Sprite(slot(16, 16), floatArrayOf(0f, 0f, 0.01f, 0.01f), 1f, ++made)
        val k = scaleFor(w, h) * q; val pad = 2f / k
        val bw = up((w * k).roundToInt() + 4); val bh = up((h * k).roundToInt() + 4)
        val b = slot(bw, bh)
        val x0 = v[0] - pad; val y0 = v[1] - pad
        val c = Canvas(b); c.scale(k, k); c.translate(-x0, -y0)
        renderer.draw(c, v.copyOfRange(4, v.size), project::bitmap)
        return Sprite(b, floatArrayOf(x0, y0, x0 + bw / k, y0 + bh / k), k, ++made)
    }
    /** المقاس يتقرّب لفوگ حتى نفس الصورة تنفع هواي إطارات. */
    private fun up(n: Int) = (n + 63) / 64 * 64

    private fun slot(w: Int, h: Int): Bitmap = synchronized(pool) {
        val i = pool.indices.first { pool[it].let { b -> b == null || b !== latest?.bmp && b !== prev && b !== pinned && b !== shown } }
        val b = pool[i]
        if (b != null && b.width == w && b.height == h) b.apply { eraseColor(0) } else Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888).also { pool[i] = it }
    }

    companion object { private const val MAX_PIXELS = 2_400_000f }
}

/** ألوان المسرح: (سما فوك، سما جوه، أرض قريبة، خطوط). */
class Floor(val name: String, val top: Int, val low: Int, val ground: Int, val line: Int) {
    companion object {
        val ALL = listOf(
            Floor("استوديو", 0xFFB9D6F2.toInt(), 0xFFF3F7FC.toInt(), 0xFFD9DEE6.toInt(), 0xFF6B7687.toInt()),
            Floor("ليل", 0xFF0E1020.toInt(), 0xFF2B2F52.toInt(), 0xFF1B1E33.toInt(), 0xFF7C86C8.toInt()),
            Floor("غروب", 0xFF4B2E63.toInt(), 0xFFFFB27A.toInt(), 0xFF7A4A55.toInt(), 0xFFFFD9B0.toInt()),
            Floor("عشب", 0xFF6DB9F0.toInt(), 0xFFE2F4FF.toInt(), 0xFF7DBB57.toInt(), 0xFF3F7A2C.toInt()),
            Floor("أبيض", -1, -1, 0xFFF4F4F4.toInt(), 0xFFB0B0B0.toInt()),
            Floor("كروما خضرة", 0xFF00B140.toInt(), 0xFF00B140.toInt(), 0xFF00B140.toInt(), 0xFF007A2C.toInt()),
        )
    }
}

/** يرسم المسرح: سما، أرض، ظل، والشخصيات من الأبعد للأقرب. نفسه للشاشة وللفيديو. */
class StagePainter {
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }
    private val img = Paint(Paint.FILTER_BITMAP_FLAG or Paint.ANTI_ALIAS_FLAG)
    private val shade = Paint(Paint.FILTER_BITMAP_FLAG).apply { colorFilter = PorterDuffColorFilter(0xFF000000.toInt(), PorterDuff.Mode.SRC_IN); alpha = 60 }
    private val m = Matrix(); private val path = Path()
    private val q = FloatArray(12); private val src = FloatArray(8); private val dst = FloatArray(8)

    /** يرجع بكسل لكل وحدة رسم لأقرب نسخة (حتى الأصل ينرسم بدقة تكفي). */
    fun draw(c: Canvas, w: Float, h: Float, cam: Cam, set: StageSetup, body: Body, s: Sprite?): Float {
        val l = Lens(cam, w, h); val f = Floor.ALL[Math.floorMod(set.floor, Floor.ALL.size)]
        c.save(); c.clipRect(0f, 0f, w, h)
        fill.shader = LinearGradient(0f, 0f, 0f, h, f.top, f.low, Shader.TileMode.CLAMP); c.drawRect(0f, 0f, w, h, fill); fill.shader = null
        ground(c, l, f)
        val slots = set.slots(body.wide)
        if (set.grid) grid(c, l, f)
        val v = FloatArray(3)
        val far = slots.map { p -> l.view(p[0], 0.5f, p[1], v); p to v[2] }.sortedByDescending { it.second }
        if (s != null) {
            if (set.shadow) for ((p, _) in far) put(c, l, p, body, s, set.facing, true)
            for ((p, _) in far) put(c, l, p, body, s, set.facing, false)
        }
        c.restore()
        val near = far.minOf { max(it.second, 0.25f) }
        return l.focal / near / body.height
    }

    private fun put(c: Canvas, l: Lens, p: FloatArray, body: Body, s: Sprite, facing: Boolean, shadow: Boolean) {
        body.quad(l, p, s.region, facing, q, shadow)
        for (k in 0..3) if (q[k * 3 + 2] < Lens.NEAR) return
        var x0 = Float.MAX_VALUE; var x1 = -Float.MAX_VALUE; var y0 = Float.MAX_VALUE; var y1 = -Float.MAX_VALUE
        for (k in 0..3) { val x = l.sx(q, k * 3); val y = l.sy(q, k * 3); dst[k * 2] = x; dst[k * 2 + 1] = y; x0 = min(x0, x); x1 = max(x1, x); y0 = min(y0, y); y1 = max(y1, y) }
        if (x1 < 0 || y1 < 0 || x0 > l.w || y0 > l.h) return
        val bw = s.bmp.width.toFloat(); val bh = s.bmp.height.toFloat()
        src[0] = 0f; src[1] = 0f; src[2] = bw; src[3] = 0f; src[4] = bw; src[5] = bh; src[6] = 0f; src[7] = bh
        if (m.setPolyToPoly(src, 0, dst, 0, 4)) c.drawBitmap(s.bmp, m, if (shadow) shade else img)
    }

    private fun ground(c: Canvas, l: Lens, f: Floor) {
        val e = 300f; val o = floatArrayOf(l.cam.ex, l.cam.ez)
        val pts = clipNear(listOf(-1f to -1f, 1f to -1f, 1f to 1f, -1f to 1f).map { (a, b) -> FloatArray(3).also { l.view(o[0] + a * e, 0f, o[1] + b * e, it) } })
        if (pts.size < 3) return
        path.rewind(); pts.forEachIndexed { i, p -> if (i == 0) path.moveTo(l.sx(p), l.sy(p)) else path.lineTo(l.sx(p), l.sy(p)) }; path.close()
        fill.color = f.ground; c.drawPath(path, fill)
    }

    private fun grid(c: Canvas, l: Lens, f: Floor) {
        // خطوط كل نص طول شخصية حول المكان الي نباوع عليه، وتخف كلما بعدت
        val n = 24; val step = if (l.cam.dist > 18f) 2f else 0.5f
        val gx = floor(l.cam.tx / step) * step; val gz = floor(l.cam.tz / step) * step
        line.color = f.line; line.strokeWidth = max(1f, l.h / 700f)
        for (i in -n..n) {
            line.alpha = (120 * (1f - abs(i) / (n + 1f))).toInt()
            seg(c, l, gx + i * step, gz - n * step, gx + i * step, gz + n * step); seg(c, l, gx - n * step, gz + i * step, gx + n * step, gz + i * step)
        }
    }
    private val a = FloatArray(3); private val b = FloatArray(3)
    private fun seg(c: Canvas, l: Lens, x0: Float, z0: Float, x1: Float, z1: Float) {
        l.view(x0, 0f, z0, a); l.view(x1, 0f, z1, b)
        if (a[2] < Lens.NEAR && b[2] < Lens.NEAR) return
        val (p, r) = if (a[2] < b[2]) a to b else b to a
        if (p[2] < Lens.NEAR) { val t = (Lens.NEAR - p[2]) / (r[2] - p[2]); p[0] += (r[0] - p[0]) * t; p[1] += (r[1] - p[1]) * t; p[2] = Lens.NEAR }
        c.drawLine(l.sx(p), l.sy(p), l.sx(r), l.sy(r), line)
    }
}

/** وين تروح إطارات الفيديو (كاتب MP4 الحقيقي، أو فحص). */
interface FrameSink { fun frame(b: Bitmap, us: Long); fun finish(); fun cancel() }

/**
 * يسجل المشهد المعروض بخيط لوحده: نفس الكاميرا ونفس الشخصيات ونفس اللحظة، بدقة الفيديو مو بدقة الشاشة.
 * كل إطار ينكتب بوقته الحقيقي، فإذا الجهاز تأخر تقل الإطارات وما تبطى الحركة.
 */
class StageRecorder(private val w: Int, private val h: Int, private val fps: Int, private val sink: FrameSink, private val paint: (Canvas, Float, Float) -> Boolean, private val done: (Result<Int>) -> Unit) {
    @Volatile var paused = false; private set
    @Volatile private var stop = false
    @Volatile var us = 0L; private set
    @Volatile var frames = 0; private set
    private val lock = Object()
    private val thread = Thread({ run() }, "risha-live-rec").apply { isDaemon = true }
    fun start() = thread.start()
    fun pause(on: Boolean) { synchronized(lock) { paused = on; lock.notifyAll() } }
    fun stop() { synchronized(lock) { stop = true; lock.notifyAll() } }

    private fun run() {
        val r = runCatching {
            val b = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888); val c = Canvas(b)
            val gap = 1_000_000L / fps
            var last = System.nanoTime() / 1000; var due = 0L
            while (!stop) {
                val now = System.nanoTime() / 1000
                if (paused) { synchronized(lock) { while (paused && !stop) lock.wait(500) }; last = System.nanoTime() / 1000; continue }
                us += now - last; last = now
                if (us < due) { synchronized(lock) { if (!stop && !paused) lock.wait(max(1L, (due - us) / 1000)) }; continue }
                if (!paint(c, w.toFloat(), h.toFloat())) { synchronized(lock) { lock.wait(15) }; continue }
                sink.frame(b, us); frames++
                due = us / gap * gap + gap
            }
            check(frames > 0) { "التسجيل كلش قصير، ما لحگ ياخذ ولا إطار" }
            sink.finish(); frames
        }
        if (r.isFailure) runCatching { sink.cancel() }
        done(r)
    }
}
