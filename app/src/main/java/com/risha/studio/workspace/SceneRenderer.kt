package com.risha.studio.workspace

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import android.os.Handler
import android.os.Looper
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.risha.studio.engine.Cuts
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
 * وقت التعديل ترتسم دائماً بالدقة الكاملة (بدون تغويش)، ومقسومة شرايط على كم نواة حتى تخلص بسرعة. المشاهد الخفيفة ترتسم مباشرة مثل قبل.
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
    /** رسّامين الشرايط: كل واحد إله رسّامه (ذاكرة النقوش مالته). */
    private val bands = (Runtime.getRuntime().availableProcessors() - 2).coerceIn(1, 4)
    private val hands = Array(bands) { Renderer() }
    private val strips = arrayOfNulls<Bitmap>(4)
    private var helpers: java.util.concurrent.ExecutorService? = null
    /** المؤثرات (ضبابية، توهج...) تحتاج الصورة كاملة، فمشهدها ينرسم بخيط واحد. */
    private var wholeOnly = true
    init { com.risha.studio.engine.Mem.watch(this) { it.drop() } }
    /** ضغط ذاكرة: الإطارات الجاهزة تنشال (تنرسم من جديد). الصورة المعروضة تبقى. */
    private fun drop() { synchronized(film) { film.clear(); filmBytes = 0; film.notifyAllSafe() } }
    /**
     * فيلم التشغيل: كل إطار ينرسم مرة وحدة بالدقة الكاملة (بدون تشويش)، من كم نواة سوه، وينحفظ مضغوط بدون أي فقدان.
     * إذا الذاكرة ما تكفي كل الإطارات، يبقى الي گدام مؤشر التشغيل والي وراه ينشال.
     */
    private val film = HashMap<Int, Packed>()
    private var filmReq: Req? = null
    private var filmBytes = 0L
    private val busyFrames = HashSet<Int>()
    private val filmMax = Runtime.getRuntime().maxMemory() / 4
    private var crew = emptyList<Thread>()
    private var shown = -1
    /** معدل وقت رسم الإطار بالفيلم: الجهاز البطيء يرسم گدام المؤشر بهالقد حتى الإطار يوصل بوقته. */
    @Volatile private var paintMs = 0f

    /** ينادى من رسم اللوحة: آخر طلب هو الي يتنفذ (القديم ينشال). */
    fun request(r: Req) {
        if (r == asked || closed) return
        asked = r
        synchronized(lock) {
            next = r; lock.notifyAll()
            if (worker == null) worker = Thread({ loop() }, "risha-scene").apply { isDaemon = true; priority = Thread.NORM_PRIORITY - 1; start() }
        }
    }

    fun close() { closed = true; helpers?.shutdown(); synchronized(lock) { next = null; lock.notifyAll() }; synchronized(film) { film.clear(); film.notifyAllSafe() } }

    private fun loop() {
        while (!closed) {
            val r = synchronized(lock) {
                if (next == null) lock.wait(30_000)
                next.also { next = null }
            }
            if (closed) break
            if (r == null) continue
            runCatching {
                if (r.playing) { play(r); return@runCatching }
                stopFilm()
                show(render(r, 1f, take(r, 1f)) ?: return@runCatching)
            }.onFailure { android.util.Log.w("Risha", "scene render", it) }
        }
    }

    private fun Any.notifyAllSafe() { @Suppress("PLATFORM_CLASS_MAPPED_TO_KOTLIN") (this as Object).notifyAll() }
    private fun stopFilm() = synchronized(film) { film.clear(); filmBytes = 0; filmReq = null; shown = -1; film.notifyAllSafe() }

    /** إطار مطلوب أثناء التشغيل: نعرض أقرب إطار جاهز إله (نفسه، أو الي قبله بشوية إذا الجهاز بعده يرسم). */
    private fun play(r: Req) {
        val n = st.project.summary.frames.coerceAtLeast(1)
        val best = synchronized(film) {
            val same = filmReq?.let { it.copy(frame = 0) == r.copy(frame = 0) } == true
            if (!same) { film.clear(); filmBytes = 0; busyFrames.clear(); shown = -1 }
            filmReq = r
            if (crew.none { it.isAlive }) crew = (0 until workers()).map { Thread({ paint() }, "risha-film$it").apply { isDaemon = true; priority = Thread.NORM_PRIORITY - 1; start() } }
            film.notifyAllSafe()
            // أقرب إطار جاهز ورا المؤشر؛ إذا الجهاز متأخر هواي ناخذ الأبعد بدل ما الشاشة توگف
            (0..n / 2).asSequence().map { (r.frame - it + n) % n }.firstOrNull { it in film }?.takeIf { it != shown }?.let { shown = it; it to film.getValue(it) }
        } ?: return
        val b = take(r, 1f)
        best.second.into(b)
        show(Shot(b, r.copy(frame = best.first), 1f))
    }

    /** نواتين للأقل، وثلاثة إذا الجهاز بيه ثمان نوى؛ نخلي نوى فارغة للشاشة والصوت. */
    private fun workers() = (Runtime.getRuntime().availableProcessors() / 2 - 1).coerceIn(1, 3)

    /** رسّام الفيلم: ياخذ أقرب إطار ناقص گدام المؤشر، يرسمه كامل ويحفظه. ينتهي من يوگف التشغيل. */
    private fun paint() {
        val own = Renderer(); val trail = Trail(); var b: Bitmap? = null; var fails = 0
        while (!closed) {
            var r: Req? = null; var f = -1
            synchronized(film) {
                val a = filmReq ?: return
                val n = st.project.summary.frames.coerceAtLeast(1)
                val lead = (paintMs * st.project.summary.fps / 1000f).toInt().coerceIn(0, n / 4)
                f = (0 until n).asSequence().map { (a.frame + lead + it) % n }.firstOrNull { it !in film && it !in busyFrames && room(a.frame, it, n) } ?: -1
                if (f < 0) { @Suppress("PLATFORM_CLASS_MAPPED_TO_KOTLIN") (film as Object).wait(500) } else { r = a; busyFrames += f }
            }
            val q = r ?: continue
            val started = System.nanoTime()
            val got = runCatching {
                val m = b?.takeIf { it.width == q.w.coerceAtLeast(1) && it.height == q.h.coerceAtLeast(1) }?: Bitmap.createBitmap(q.w.coerceAtLeast(1), q.h.coerceAtLeast(1), Bitmap.Config.ARGB_8888)
                b = m
                render(q.copy(frame = f), 1f, m, own, trail)?.let { Packed.of(m) }
            }.onFailure { android.util.Log.w("Risha", "film", it) }
            // الذاكرة خلصت: نفرّغ ونكمل، مو نوگف التشغيل
            if (got.exceptionOrNull() is OutOfMemoryError && ++fails <= 3) { b = null; com.risha.studio.engine.Mem.trim(); synchronized(film) { busyFrames -= f }; continue }
            val p = got.getOrNull()
            if (p != null) { fails = 0; val ms = (System.nanoTime() - started) / 1e6f; paintMs = if (paintMs == 0f) ms else paintMs * 0.8f + ms * 0.2f }
            val poke = synchronized(film) {
                busyFrames -= f
                val a = filmReq ?: return
                if (p == null) { filmReq = null; return }
                // المشهد تغير أثناء الرسم: هالإطار قديم
                if (a.copy(frame = 0) != q.copy(frame = 0)) return@synchronized null
                film.put(f, p)?.let { filmBytes -= it.bytes }; filmBytes += p.bytes
                a.takeIf { f == it.frame || shown < 0 }
            }
            // الإطار الي ينتظره المؤشر خلص: ينعرض هسه بدون ما ننتظر الإطار الجاي
            if (poke != null) synchronized(lock) { if (next == null) { next = poke; lock.notifyAll() } }
        }
    }

    /** أكو مكان لإطار [f]؟ إذا الذاكرة مليانة ينشال أبعد إطار عن المؤشر (الي مرّ قبل شوي)، بشرط يكون أبعد منه. */
    private fun room(at: Int, f: Int, n: Int): Boolean {
        if (film.isEmpty()) return true
        val one = filmBytes / film.size
        while (filmBytes + one * (busyFrames.size + 1) > filmMax) {
            val far = film.keys.maxByOrNull { (it - at + n) % n } ?: return true
            if ((far - at + n) % n <= (f - at + n) % n) return false
            film.remove(far)?.let { filmBytes -= it.bytes }
        }
        return true
    }

    private fun show(s: Shot) { ui.post { if (!closed) { shot = s; st.ghost = null } } }

    /** صورة من المخزن: ثلاث صور تتناوب حتى ما نكتب على الصورة الي تنعرض. */
    private fun take(r: Req, q: Float): Bitmap {
        val w = (r.w * q).toInt().coerceAtLeast(1); val h = (r.h * q).toInt().coerceAtLeast(1)
        if (pool.size >= 4) { val b = pool.removeFirst(); if (b.width == w && b.height == h) { pool.addLast(b); return b } }
        return Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888).also { pool.addLast(it) }
    }

    /** آخر صورة كاملة انرسمت وشنو چان بيها، حتى المرة الجاية نرسم الجزء الي تغير بس. */
    private class Trail {
        var bmp: Bitmap? = null; var req: Req? = null; var size = 0L
        var cuts = emptyList<Cuts>(); var pics = emptyList<LongArray>()
    }
    private val trail = Trail()

    /** الأماكن الي تغيرت بالبكسل بين آخر صورة بالأثر وهذي القوائم. فارغ = نفسها، null = من جديد. */
    private fun dirty(t: Trail, r: Req, q: Float, w: Int, h: Int, size: Long, cuts: List<Cuts>, pics: List<LongArray>): List<Rect>? {
        val o = t.req ?: return null; val b = t.bmp ?: return null
        if (b.isRecycled || b.width != w || b.height != h || t.size != size || o.view != r.view || o.trace != r.trace || cuts.size != t.cuts.size) return null
        if (o.onion.map { it.copy(frame = 0) } != r.onion.map { it.copy(frame = 0) } || r.onion.any { it.shifted }) return null
        val out = ArrayList<Rect>(); val m = Matrix().apply { setScale(q, q); preConcat(r.view.matrix()) }; val a = RectF()
        fun area(x: Rect) = x.width().toLong() * x.height()
        for (k in cuts.indices) {
            val d = cuts[k].changed(t.cuts[k], pics[k], t.pics[k]) ?: return null
            for (i in d.indices step 4) {
                a.set(d[i], d[i + 1], d[i + 2], d[i + 3]); m.mapRect(a)
                val n = Rect(); a.roundOut(n); n.inset(-2, -2); if (n.intersect(0, 0, w, h)) out.add(n)
            }
        }
        // القريبات ينجمعن سوية؛ البعيدات يبقن منفصلات (شخصية بجهة ودخان بجهة)، وأكثر شي 4
        while (true) {
            var bi = -1; var bj = -1; var best = Long.MAX_VALUE
            for (i in out.indices) for (j in i + 1 until out.size) { val u = Rect(out[i]); u.union(out[j]); val c = area(u) - area(out[i]) - area(out[j]); if (Rect.intersects(out[i], out[j]) || c < best) { best = if (Rect.intersects(out[i], out[j])) Long.MIN_VALUE else c; bi = i; bj = j }; if (best == Long.MIN_VALUE) break }
            if (bi < 0 || (out.size <= 4 && best > area(out[bi]) / 8 + area(out[bj]) / 8)) break
            out[bi].union(out[bj]); out.removeAt(bj)
        }
        // أغلب الصورة تغيرت: الرسم الكامل أسرع من النسخ والترقيع
        return out.takeIf { o -> o.sumOf { area(it) } < w.toLong() * h * 6 / 10 }
    }

    private fun render(r: Req, q: Float, into: Bitmap, renderer: Renderer = this.renderer, trail: Trail = this.trail): Shot? {
        if (!st.project.isOpen) return null
        val ghosts = r.onion.map { g -> g to st.project.drawList(g.frame.toFloat()) }
        val list = st.project.drawList(r.frame.toFloat())
        size = list.size
        val s = st.project.summary; val doc = s.width.toLong() shl 32 or s.height.toLong()
        val lists = ghosts.map { it.second } + list
        val cuts = lists.mapNotNull { Cuts.of(it) }
        val pics = cuts.map { c -> LongArray(c.count) { c.pictures(it, st.project::bitmap) } }
        val part = if (cuts.size == lists.size && partial) dirty(trail, r, q, into.width, into.height, doc, cuts, pics) else null
        trail.req = null // إذا طاح الرسم بالنص ما نعتمد على هالصورة
        if (part == null) into.eraseColor(0)
        else if (trail.bmp !== into) Canvas(into).drawBitmap(trail.bmp!!, 0f, 0f, copy)
        val main = renderer === this.renderer
        for (area in part ?: listOf(Rect(0, 0, into.width, into.height))) {
            if (main && !wholeOnly && bands > 1 && area.height() >= 240 && split(r, q, into, ghosts, list, area)) continue
            val c = Canvas(into); c.clipRect(area); if (part != null) c.drawColor(0, android.graphics.PorterDuff.Mode.CLEAR)
            paintPart(c, renderer, r, q, 0, 0, ghosts, list)
            if (main) wholeOnly = renderer.usedFx
        }
        if (cuts.size == lists.size) { trail.bmp = into; trail.req = r; trail.size = doc; trail.cuts = cuts; trail.pics = pics }
        return Shot(into, r, q)
    }

    private val copy = Paint().apply { xfermode = android.graphics.PorterDuffXfermode(android.graphics.PorterDuff.Mode.SRC) }

    private fun paintPart(c: Canvas, renderer: Renderer, r: Req, q: Float, left: Int, top: Int, ghosts: List<Pair<Ghost, FloatArray>>, list: FloatArray) {
        val s = st.project.summary
        c.translate(-left.toFloat(), -top.toFloat()); c.scale(q, q); c.concat(r.view.matrix())
        c.clipRect(0f, 0f, s.width.toFloat(), s.height.toFloat())
        ghosts.forEach { (g, l) ->
            c.save()
            if (g.shifted) { c.translate(r.trace[0], r.trace[1]); c.rotate(r.trace[2], s.width / 2f, s.height / 2f) }
            renderer.draw(c, l, st.project::bitmap, g.tint, g.alpha)
            c.restore()
        }
        renderer.draw(c, list, st.project::bitmap)
    }

    /** يقسم المستطيل شرايط أفقية وكل شريط ينرسم بنواة. false = صارت مشكلة ويرتسم بخيط واحد. */
    private fun split(r: Req, q: Float, into: Bitmap, ghosts: List<Pair<Ghost, FloatArray>>, list: FloatArray, area: Rect): Boolean = runCatching {
        val pool = helpers ?: java.util.concurrent.Executors.newFixedThreadPool(bands).also { helpers = it }
        val step = (area.height() + bands - 1) / bands; val w = area.width(); val n = (area.height() + step - 1) / step
        val jobs = (0 until n).map { k ->
            val h = minOf(step, area.height() - k * step)
            // الشريط يكبر بس وما يصغر، حتى ما ينحجز من جديد ويا كل حركة إصبع
            val b = strips[k]?.takeIf { it.width >= w && it.height >= h } ?: Bitmap.createBitmap(maxOf(w, strips[k]?.width ?: 0), maxOf(h, strips[k]?.height ?: 0), Bitmap.Config.ARGB_8888).also { strips[k] = it }
            pool.submit { val c = Canvas(b); c.clipRect(0, 0, w, h); c.drawColor(0, android.graphics.PorterDuff.Mode.CLEAR); paintPart(c, hands[k], r, q, area.left, area.top + k * step, ghosts, list) }
        }
        jobs.forEach { it.get() }
        wholeOnly = hands.any { it.usedFx }
        if (!wholeOnly) { val c = Canvas(into); for (k in 0 until n) { val h = minOf(step, area.height() - k * step); val y = area.top + k * step; c.drawBitmap(strips[k]!!, Rect(0, 0, w, h), Rect(area.left, y, area.right, y + h), copy) } }
        !wholeOnly
    }.onFailure { android.util.Log.w("Risha", "strips", it) }.getOrDefault(false)

    /** للفحص: نفس الطلب مرسوم هسه (بالخيط المنادي). */
    internal fun renderNow(r: Req): Bitmap = render(r, 1f, take(r, 1f))!!.bmp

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

    companion object { const val HEAVY = 14_000
        /** تنطفي بالفحص والقياس بس. */
        @Volatile internal var partial = true }
}

/** إطار مضغوط بدون فقدان: كل سطر يا نفس الي فوگه، يا مقاطع لون واحد، يا بكسلات مثل ما هي. رسم الكارتون ينضغط هواي وينفتح بسرعة. */
class Packed private constructor(private val w: Int, private val h: Int, private val data: IntArray) {
    val bytes get() = data.size * 4L + 32
    fun into(b: Bitmap) {
        require(b.width == w && b.height == h)
        val px = scratch(w * h); var i = 0; var o = 0
        val end = w * h
        while (o < end) {
            val t = data[i++]; val n = t and 0x3FFFFFFF
            when (t ushr 30) {
                0 -> { System.arraycopy(data, i, px, o, n); i += n }
                1 -> java.util.Arrays.fill(px, o, o + n, data[i++])
                // نفس السطر الي فوگ (n بكسل)؛ ينسخ سطر سطر لأن المدى يتداخل
                else -> { var k = 0; while (k < n) { val c = minOf(w, n - k); System.arraycopy(px, o + k - w, px, o + k, c); k += c } }
            }
            o += n
        }
        b.copyPixelsFromBuffer(java.nio.IntBuffer.wrap(px, 0, end))
    }

    companion object {
        private val tmp = ThreadLocal<IntArray>()
        private fun scratch(n: Int): IntArray = tmp.get()?.takeIf { it.size >= n } ?: IntArray(n).also { tmp.set(it) }
        fun of(b: Bitmap): Packed {
            val w = b.width; val h = b.height; val end = w * h
            val px = scratch(end)
            b.copyPixelsToBuffer(java.nio.IntBuffer.wrap(px, 0, end))
            var out = IntArray(end / 8 + 64); var n = 0
            fun need(k: Int) { if (n + k > out.size) out = out.copyOf(maxOf(out.size + out.size / 2, n + k)) }
            var o = 0; var lit = 0
            fun flush(at: Int) { if (at > lit) { val k = at - lit; need(k + 1); out[n++] = k; System.arraycopy(px, lit, out, n, k); n += k } }
            while (o < end) {
                var up = 0
                if (o >= w) while (o + up < end && px[o + up] == px[o + up - w]) up++
                if (up >= 4) { flush(o); need(1); out[n++] = up or (2 shl 30); o += up; lit = o; continue }
                val c = px[o]; var run = 1
                while (o + run < end && px[o + run] == c) run++
                if (run >= 4) { flush(o); need(2); out[n++] = run or (1 shl 30); out[n++] = c; o += run; lit = o; continue }
                o++
            }
            flush(end)
            return Packed(w, h, out.copyOf(n))
        }
    }
}
