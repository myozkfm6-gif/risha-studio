package com.risha.studio

import android.graphics.*
import com.risha.studio.engine.Project
import com.risha.studio.engine.Renderer
import com.risha.studio.home.ProjectStore
import com.risha.studio.workspace.*
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/** السلاسة: الشكل المحفوظ يطلع نفس البكسل بالضبط، والإعادة ما تنادي المحرك، ووقت الواجهة بكل إطار تشغيل. */
@RunWith(RobolectricTestRunner::class) @GraphicsMode(GraphicsMode.Mode.NATIVE) @Config(sdk = [35], qualifiers = "w960dp-h465dp-land-xhdpi")
class SmoothTest : LabKit() {
    private fun files(n: Int) = File("src/main/assets/examples").walk().filter { it.extension == "risha" }.sortedBy { it.length() }.toList().let { l -> (0 until n).map { l[it * (l.size - 1) / (n - 1)] } }
    private fun open(f: File) = Project.open(File(ctx.filesDir, "s_${f.name}").also { f.copyTo(it, true) }).first

    @Test fun keptShapesAreIdentical() {
        val bmp = { Bitmap.createBitmap(640, 480, Bitmap.Config.ARGB_8888) }; var cold = 0L; var warm = 0L; var eng = 0L; var n = 0
        for (f in files(14)) {
            val p = open(f); val old = Renderer(); val s = p.summary; val k = minOf(640f / s.width, 480f / s.height)
            for (fr in listOf(0, s.frames / 3, s.frames / 2)) {
                var t = System.nanoTime(); val l = p.drawList(fr.toFloat()); eng += System.nanoTime() - t
                fun go(r: Renderer): Bitmap { val b = bmp(); val c = Canvas(b); c.scale(k, k); r.draw(c, l, p::bitmap); return b }
                t = System.nanoTime(); val a = go(Renderer()); cold += System.nanoTime() - t
                go(old); go(old); t = System.nanoTime(); val b = go(old); warm += System.nanoTime() - t; n++
                assertTrue("${f.name} إطار $fr تغير بكسل", a.sameAs(b))
            }
            p.close()
        }
        println("LAB إطار: محرك ${eng / n / 1000} رسم أول ${cold / n / 1000} رسم محفوظ ${warm / n / 1000} (مايكرو ثانية، $n إطار)")
    }

    /** شكد يفرق الرسم القديم عن نفسه إذا انقص من مكان ثاني (تقريب النظام، مو غلط منا). */
    @Test fun clipNoise() {
        for (f in files(12)) { val p = open(f); val s = p.summary; val k = minOf(1600f / s.width, 900f / s.height); val l = p.drawList(0f)
            fun go(cut: Int): Bitmap { val b = Bitmap.createBitmap(1640, 920, Bitmap.Config.ARGB_8888); var x = 0
                while (x < 1640) { val c = Canvas(b); c.clipRect(x, 0, minOf(1640, x + cut), 920); c.translate(20f, 10f); c.scale(k, k); Renderer().draw(c, l, p::bitmap); x += cut }; return b }
            val a = go(1640); val b = go(333); var n = 0; for (y in 0 until 920) for (x in 0 until 1640) if (a.getPixel(x, y) != b.getPixel(x, y)) n++
            println("LAB ضجيج القص ${f.name}: أكبر ${differ(a, b)} عدد $n"); p.close() }
    }

    /** أكبر فرق لون مثل ما يبين على ورقة بيضاء، وعدد البكسلات الي تفرق أكثر من 8. */
    private fun differ(a: Bitmap, b: Bitmap): Pair<Int, Int> { fun flat(q: Bitmap): IntArray { val w = Bitmap.createBitmap(q.width, q.height, Bitmap.Config.ARGB_8888); Canvas(w).apply { drawColor(-1); drawBitmap(q, 0f, 0f, null) }; return IntArray(q.width * q.height).also { w.getPixels(it, 0, q.width, 0, 0, q.width, q.height) } }
        val x = flat(a); val y = flat(b); var m = 0; var n = 0
        for (i in x.indices) if (x[i] != y[i]) { var d = 0; for (s in intArrayOf(0, 8, 16)) d = maxOf(d, kotlin.math.abs(((x[i] ushr s) and 255) - ((y[i] ushr s) and 255))); m = maxOf(m, d); if (d > 8) n++ }
        return m to n }

    /** الرسم الجزئي لازم يطلع مثل الرسم الكامل، وكم أسرع. */
    @Test fun partialPaintMatchesFull() {
        var tf = 0L; var tp = 0L; var n = 0; var bad = ""; var playF = 0L; var playP = 0L; var dragF = 0L; var dragP = 0L
        val extra = System.getenv("HEAVY_DIR")?.let { d -> File(d).listFiles()!!.filter { it.extension == "risha" }.sorted() } ?: emptyList()
        for (f in files(12) + extra) {
            val p = open(f); val s = p.summary; val k = minOf(1600f / s.width, 900f / s.height)
            val v = View(scale = k, ox = 20f, oy = 10f)
            val part = SceneRenderer(WorkState(p)); val full = SceneRenderer(WorkState(p)); var ff = 0L; var pp = 0L; var m = 0; var z = 0; var cnt = 0; var eng = 0L; var fl = 0
            // التشغيل: إطار ورا إطار، وبعدها سحب عظم
            val bone = s.bones.let { it.getOrNull(it.size * 2 / 3)?.id }
            for (i in 0 until 12) {
                val fr = if (i < 6) (s.frames / 3 + i) % s.frames else 0
                if (i >= 6 && bone != null) runCatching { p.call("pose", org.json.JSONObject().put("frame", 0).put("bone", bone).put("x", 300 + i * 4).put("y", 200).put("mode", "rotate").put("setup", false)) }
                val r = SceneRenderer.Req(i.toLong(), fr, v, 1640, 920, emptyList(), listOf(0f, 0f, 0f), false)
                var t = System.nanoTime(); val dl = p.drawList(fr.toFloat()); if (i > 0) { eng += System.nanoTime() - t; fl = dl.size }
                SceneRenderer.partial = true; t = System.nanoTime(); val a = part.renderNow(r); val d1 = System.nanoTime() - t
                SceneRenderer.partial = false; t = System.nanoTime(); val b = full.renderNow(r); val d2 = System.nanoTime() - t
                if (i != 0 && i != 6) { pp += d1; ff += d2; z++ }
                val (w, c) = differ(a, b); m = maxOf(m, w); cnt = maxOf(cnt, c); if (i in 1..5) { playF += d2; playP += d1 } else if (i > 6) { dragF += d2; dragP += d1 }
            }
            SceneRenderer.partial = true
            tf += ff; tp += pp; n += z; if (cnt > 1800) bad += " ${f.name}:$m"
            println("LAB جزئي ${f.name.take(30)}: كامل ${ff / z / 1000} جزئي ${pp / z / 1000} مايكرو (منها المحرك ${eng / 11 / 1000}، $fl رقم)، أكبر فرق لون $m بعدد $cnt بكسل"); part.close(); full.close(); p.close()
        }
        println("LAB جزئي تشغيل ${playF * 10 / playP / 10.0}× سحب ${dragF * 10 / dragP / 10.0}×"); println("LAB جزئي المجموع: كامل ${tf / n / 1000} جزئي ${tp / n / 1000} مايكرو")
        assertEquals("فرق لون بالرسم الجزئي", "", bad)
    }

    @Test fun loopComesFromMemory() {
        val p = open(files(14)[6]); val st = WorkState(p); val a = (0 until p.summary.frames).map { st.cachedDrawList(it) }; val b = (0 until p.summary.frames).map { st.cachedDrawList(it) }
        a.indices.forEach { assertSame("إطار $it انحسب من جديد", a[it], b[it]) }
        st.redraw(); assertSame("سحب التحديد ما يعيد حساب الرسمة", a[0], st.cachedDrawList(0))
        st.touch(); assertNotSame("بعد التعديل لازم ينحسب من جديد", a[0], st.cachedDrawList(0))
    }

    @Test fun playbackCost() {
        val p = open(files(14)[6]); val a = screen { WorkspaceScreen(p, ProjectStore(ctx)) {} }; spin(700); val st = PadDriver::class.java.getDeclaredField("st").apply { isAccessible = true }.get(com.risha.studio.engine.Pad.user) as WorkState
        val rec = RecordingCanvasHost(a)
        fun run(): Pair<Long, Int> { val f0 = st.frame; var t = 0L; var changed = 0; var last = f0; repeat(90) { val x = System.nanoTime(); spin(33); rec.draw(); t += System.nanoTime() - x; if (st.frame != last) changed++; last = st.frame }; return t / 90 / 1000 to changed }
        run(); val idle = run(); st.playing = true; run(); val play = if (System.getenv("PROF") != null) Prof(Thread.currentThread()).use { run() } else run(); println("LAB واجهة ${p.summary.frames} إطار: واگف ${idle.first} مايكرو، تشغيل ${play.first} مايكرو (تغير ${play.second})")
        assertTrue(play.second > 15)
    }
}

/** عيّنات من مكدس الخيط الرئيسي: وين يروح الوقت (بس وي PROF). */
class Prof(t: Thread) : AutoCloseable {
    @Volatile private var on = true; private val self = HashMap<String, Int>(); private val incl = HashMap<String, Int>(); private var n = 0
    private val th = Thread { while (on) { val s = t.stackTrace; if (s.isNotEmpty()) { n++; self.merge("${s[0].className.substringAfterLast('.')}.${s[0].methodName}", 1, Int::plus)
        s.map { "${it.className.removePrefix("androidx.compose.")}.${it.methodName}" }.toSet().forEach { incl.merge(it, 1, Int::plus) } }; Thread.sleep(1) } }.apply { start() }
    override fun close() { on = false; th.join(); println("LAB عينات $n"); self.entries.sortedByDescending { it.value }.take(14).forEach { println("LAB self ${it.value * 100 / n}% ${it.key}") }
        incl.entries.filter { "risha" in it.key || "composer" in it.key.lowercase() || "erform" in it.key || "measureAndLayout" in it.key || "recompose" in it.key }.sortedByDescending { it.value }.take(45).forEach { println("LAB incl ${it.value * 100 / n}% ${it.key}") } }
}

/** يسجّل رسم الشاشة بقائمة أوامر مثل ما يسوي الأندرويد قبل كرت الشاشة. */
class RecordingCanvasHost(private val a: android.app.Activity) {
    private val pic = Picture()
    fun draw() { val c = pic.beginRecording(1920, 930); a.window.decorView.draw(c); pic.endRecording() }
}

/** لقطات الوضع الغامق للشاشات الي تتفحص بالعين. */
@RunWith(RobolectricTestRunner::class) @GraphicsMode(GraphicsMode.Mode.NATIVE) @Config(sdk = [35], qualifiers = "w411dp-h891dp-xhdpi")
class DarkScreensTest : LabKit() {
    @Test fun go() {
        com.risha.studio.ui.ThemePrefs.mode = 2; val st = ProjectStore(ctx)
        snap(screen { com.risha.studio.learn.LearnScreen {} }, "d_learn.png")
        screen { com.risha.studio.market.MarketScreen(st) }.let { fun live() = repeat(40) { _ -> spin(32); snap(it, "d_x.png") }
            live(); snap(it, "d_market.png"); tap(it, 200f * 2, 114f * 2); live(); snap(it, "d_people.png") }
        snap(screen { com.risha.studio.onboarding.OnboardingScreen {} }, "d_intro.png")
    }
}
