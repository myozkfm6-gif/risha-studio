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
