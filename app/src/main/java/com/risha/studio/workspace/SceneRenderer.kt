package com.risha.studio.workspace

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.os.Handler
import android.os.Looper
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.risha.studio.engine.Renderer
import kotlin.math.abs

/** مصفوفة العرض (إزاحة، لف، تكبير، قلب) بنفس ترتيب رسم اللوحة. */
fun View.matrix(): Matrix = Matrix().apply {
    preTranslate(ox, oy); preRotate(Math.toDegrees(rot.toDouble()).toFloat()); preScale(scale, scale)
    if (flipped) { preTranslate(flipW, 0f); preScale(-1f, 1f) }
    if (flippedV) { preTranslate(0f, flipH); preScale(1f, -1f) }
}

/**
 * يرسم المشهد الثقيل (مئات الطبقات والعظام) بخيط ثاني ويعرض آخر صورة جاهزة، فالشاشة والأزرار تبقى تستجيب مهما ثقل المشهد.
 * إذا الجهاز بطيء ترتسم أول بنص الدقة، وبعدها كاملة من توقف الحركة. المشاهد الخفيفة ترتسم مباشرة مثل قبل.
 */
class SceneRenderer(private val st: WorkState) {
    /** قشر البصل: الإطار، اللون، الشفافية، وإزاحة التتبع. */
    data class Ghost(val frame: Int, val tint: Int, val alpha: Float, val shifted: Boolean)
    data class Req(val rev: Long, val frame: Int, val view: View, val w: Int, val h: Int, val onion: List<Ghost>, val trace: List<Float>, val playing: Boolean)
    class Shot(val bmp: Bitmap, val req: Req, val q: Float) {
        /** من بكسلات الصورة إلى إحداثيات المشهد. */
        val toDoc = Matrix().also { req.view.matrix().invert(it) }.apply { preScale(1f / q, 1f / q) }
    }

    var shot by mutableStateOf<Shot?>(null)
        private set
    private var size = 0
    /** قائمة رسم أكبر من هذا (بالأرقام) تعتبر ثقيلة على الخيط الرئيسي. */
    val heavy get() = size > HEAVY
    fun weigh(n: Int) { size = n }

    private val ui = Handler(Looper.getMainLooper())
    private val lock = Object()
    private var next: Req? = null
    private var asked: Req? = null
    private var worker: Thread? = null
    @Volatile private var closed = false
    private val renderer = Renderer()
    private val pool = ArrayDeque<Bitmap>()
    private var fullMs = 0f
    init { com.risha.studio.engine.Mem.watch(this) { it.drop() } }
    /** ضغط ذاكرة: الإطارات الجاهزة تنشال (تنرسم من جديد). الصورة المعروضة تبقى. */
    private fun drop() { synchronized(film) { film.clear() } }
    // إطارات التشغيل الجاهزة: أول دورة ترسمهم والدورة الثانية تعرضهم بالسرعة الحقيقية
    private val film = HashMap<Int, Shot>()
    private var filmKey: Req? = null
    private val filmMax get() = Runtime.getRuntime().maxMemory() / 5

    /** ينادى من رسم اللوحة: آخر طلب هو الي يتنفذ (القديم ينشال). */
    fun request(r: Req) {
        if (r == asked || closed) return
        asked = r
        if (r.playing) synchronized(film) { film[r.frame]?.takeIf { filmKey == r.copy(frame = 0) } }?.let { s -> ui.post { shot = s }; synchronized(lock) { next = r; lock.notifyAll() }; return }
        synchronized(lock) {
            next = r; lock.notifyAll()
            if (worker == null) worker = Thread({ loop() }, "risha-scene").apply { isDaemon = true; priority = Thread.NORM_PRIORITY - 1; start() }
        }
    }

    fun close() { closed = true; synchronized(lock) { next = null; lock.notifyAll() } }

    private fun loop() {
        var ahead: Req? = null
        while (!closed) {
            val r = synchronized(lock) {
                if (next == null && ahead == null) lock.wait(30_000)
                next.also { next = null }
            }
            if (closed) break
            runCatching {
                if (r == null) { val a = ahead ?: return@runCatching; ahead = filmStep(a); return@runCatching }
                ahead = null
                if (r.playing) { playFrame(r); ahead = r; return@runCatching }
                synchronized(film) { film.clear(); filmKey = null }
                val q = quick(r)
                if (q < 1f) { show(render(r, q, take(r, q)) ?: return@runCatching); if (synchronized(lock) { next != null }) return@runCatching }
                val t = System.nanoTime()
                show(render(r, 1f, take(r, 1f)) ?: return@runCatching)
                fullMs = (System.nanoTime() - t) / 1e6f
            }.onFailure { android.util.Log.w("Risha", "scene render", it); ahead = null }
        }
    }

    private fun quick(r: Req) = if (fullMs > 28f && r.w * r.h > 250_000) 0.5f else 1f

    private fun playFrame(r: Req) {
        val key = r.copy(frame = 0)
        synchronized(film) { if (filmKey != key) { film.clear(); filmKey = key } }
        val s = synchronized(film) { film[r.frame] } ?: render(r, filmQ(r), null)?.also { keep(it) } ?: return
        show(s)
    }
    /** دقة الفيلم: تكفي كل الإطارات بالذاكرة، وما تنزل عن ربع. */
    private fun filmQ(r: Req): Float {
        val n = st.project.summary.frames.coerceIn(1, 400)
        val fit = kotlin.math.sqrt(filmMax.toFloat() / (r.w.toFloat() * r.h * 4f * n))
        return minOf(fit, if (fullMs > 28f) 0.6f else 1f).coerceIn(0.25f, 1f)
    }
    private fun keep(s: Shot) = synchronized(film) { if ((film.size + 1L) * s.bmp.allocationByteCount <= filmMax) film[s.req.frame] = s }

    /** يجهز الإطار الجاي وقت الفراغ أثناء التشغيل. يرجع null إذا كلهم جاهزين. */
    private fun filmStep(r: Req): Req? {
        val n = st.project.summary.frames
        val f = (1..n).map { (r.frame + it) % n }.firstOrNull { k -> synchronized(film) { k !in film } } ?: return null
        val s = render(r.copy(frame = f), filmQ(r), null) ?: return null
        val before = synchronized(film) { film.size }; keep(s)
        return if (synchronized(film) { film.size } > before) r else null
    }

    private fun show(s: Shot) { ui.post { if (!closed) { shot = s; st.ghost = null } } }

    /** صورة من المخزن: ثلاث صور تتناوب حتى ما نكتب على الصورة الي تنعرض. */
    private fun take(r: Req, q: Float): Bitmap {
        val w = (r.w * q).toInt().coerceAtLeast(1); val h = (r.h * q).toInt().coerceAtLeast(1)
        if (pool.size >= 4) { val b = pool.removeFirst(); if (b.width == w && b.height == h) { b.eraseColor(0); pool.addLast(b); return b } }
        return Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888).also { pool.addLast(it) }
    }

    private fun render(r: Req, q: Float, into: Bitmap?): Shot? {
        if (!st.project.isOpen) return null
        val b = into ?: Bitmap.createBitmap((r.w * q).toInt().coerceAtLeast(1), (r.h * q).toInt().coerceAtLeast(1), Bitmap.Config.ARGB_8888)
        val s = st.project.summary
        val c = Canvas(b)
        c.scale(q, q); c.concat(r.view.matrix())
        c.clipRect(0f, 0f, s.width.toFloat(), s.height.toFloat())
        r.onion.forEach { g ->
            c.save()
            if (g.shifted) { c.translate(r.trace[0], r.trace[1]); c.rotate(r.trace[2], s.width / 2f, s.height / 2f) }
            renderer.draw(c, st.project.drawList(g.frame.toFloat()), st.project::bitmap, g.tint, g.alpha)
            c.restore()
        }
        val list = st.project.drawList(r.frame.toFloat())
        size = list.size
        renderer.draw(c, list, st.project::bitmap)
        return Shot(b, r, q)
    }

    private val paint = Paint(Paint.FILTER_BITMAP_FLAG)
    /** يرسم آخر صورة جاهزة بمكانها الصحيح حتى لو العرض تحرك بعدها. اللوحة محوّلة لإحداثيات المشهد. */
    fun draw(c: Canvas): Boolean {
        val s = shot ?: return false
        if (s.bmp.isRecycled) return false
        c.save(); c.concat(s.toDoc)
        // بنفس المقاس والمكان: بكسل ببكسل بدون تنعيم
        paint.isFilterBitmap = s.q != 1f || abs(s.req.view.scale - st.view.scale) > 1e-4f || s.req.view.rot != st.view.rot
        c.drawBitmap(s.bmp, 0f, 0f, paint); c.restore()
        return true
    }

    companion object { const val HEAVY = 14_000 }
}
