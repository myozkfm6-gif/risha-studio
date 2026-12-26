package com.risha.studio

import android.app.Activity
import android.graphics.*
import android.os.SystemClock
import android.view.MotionEvent
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import com.risha.studio.engine.Pad
import com.risha.studio.engine.Project
import com.risha.studio.engine.cmd
import com.risha.studio.home.ProjectStore
import com.risha.studio.workspace.*
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File
import java.nio.ByteBuffer
import java.time.Duration
import kotlin.math.*

/**
 * مسجّل درس «راس الثعلب»: يشغّل شاشة ريشة الحقيقية ويلمسها لمس حقيقي، ويصور كل إطار.
 * ما يشتغل ويا الاختبارات العادية: LESSON=stills (لقطة لكل خطوة) أو LESSON=video وLESSON_OUT للمجلد وLESSON_PART=1/3.
 */
@RunWith(RobolectricTestRunner::class) @GraphicsMode(GraphicsMode.Mode.NATIVE) @Config(sdk = [35], qualifiers = "w960dp-h465dp-land-xhdpi")
open class LessonVideo : LabKit() {
    protected open val partOf: String? = null
    private val W = 1920; private val H = 1080; private val UI = 930; private val FPS = 30
    private val out by lazy { File(System.getenv("LESSON_OUT") ?: "/tmp/lesson").apply { mkdirs() } }
    private val stills = System.getenv("LESSON") == "stills"
    private val part by lazy { (partOf ?: System.getenv("LESSON_PART") ?: "1/1").split("/").map { it.toInt() } }
    private lateinit var a: Activity; private lateinit var st: WorkState; private lateinit var p: Project
    private var n = 0; private var shot = 0; private var chapter = ""; private var text = ""; private var textAt = 0
    private var cx = 960f; private var cy = 700f; private var pressed = false; private var press = 0f; private var cursor = false
    private var zoom = 1f; private var zx = 960f; private var zy = 465f; private var ring: RectF? = null; private var ringAt = 0
    private var t0 = 0L; private var nano = 0L
    private val marks = org.json.JSONArray(); private val sounds = ArrayList<String>()
    private val display by lazy { ctx.resources.getFont(R.font.lalezar) }; private val body by lazy { ctx.resources.getFont(R.font.plex_semibold) }
    private val frameBmp by lazy { Bitmap.createBitmap(W, H, Bitmap.Config.ARGB_8888) }
    private val buf by lazy { ByteBuffer.allocate(W * H * 4) }
    /** المقطع الي يخص هالجزء: المشهد كله ينلعب، بس الي بيه تصوير هو جزئنا. */
    private val total = File(out, "total.txt").takeIf { it.isFile }?.readText()?.trim()?.toInt() ?: Int.MAX_VALUE
    private val mine by lazy { if (total == Int.MAX_VALUE) 0..Int.MAX_VALUE else { val k = (total + part[1] - 1) / part[1]; (part[0] - 1) * k until part[0] * k } }
    private val enc by lazy { if (stills || System.getenv("LESSON") == "count") null else ProcessBuilder("ffmpeg", "-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "bgra", "-s", "${W}x$H", "-r", "$FPS", "-i", "-", "-c:v", "libx264", "-preset", "fast", "-crf", "13", "-pix_fmt", "yuv420p", "-g", "60", File(out, "part${part[0]}.mp4").path)
        .redirectErrorStream(true).redirectOutput(File(out, "ff${part[0]}.log")).start() }

    private fun paint(c: Int, f: Typeface? = null, s: Float = 40f) = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = c; textSize = s; typeface = f }
    private fun compose() {
        val c = Canvas(frameBmp); c.drawColor(0xFF0B0F14.toInt())
        c.save(); c.clipRect(0, 0, W, UI); c.translate(W / 2f, UI / 2f); c.scale(zoom, zoom); c.translate(-zx, -zy); a.window.decorView.draw(c)
        ring?.let { r -> val k = (n - ringAt) / 30f; val g = 6f + 5f * abs(sin(k * 3.2f)); val q = paint(0xFFFFB52E.toInt()).apply { style = Paint.Style.STROKE; strokeWidth = 5f / zoom }; c.drawRoundRect(RectF(r.left - g, r.top - g, r.right + g, r.bottom + g), 18f, 18f, q) }
        if (cursor) { val r = (24f - 7f * press) / zoom.pow(0.6f); c.drawCircle(cx, cy, r + 9f * press, paint((0x40 + (0x50 * press).toInt() shl 24) or 0xFFB52E)); c.drawCircle(cx, cy, r, paint(0x66FFFFFF)); c.drawCircle(cx, cy, r, paint(-1).apply { style = Paint.Style.STROKE; strokeWidth = 3.5f / zoom }) }
        c.restore()
        // شريط الشرح: اسم الفصل يمين، والشرح تحته بخط واضح
        c.drawRect(0f, UI.toFloat(), W.toFloat(), H.toFloat(), paint(0xFF141B24.toInt())); c.drawRect(0f, UI.toFloat(), W.toFloat(), UI + 3f, paint(0xFF2A3644.toInt()))
        val e = ((n - textAt) / 9f).coerceIn(0f, 1f); val o = 1 - (1 - e).pow(3)
        val tag = paint(0xFFFFB52E.toInt(), display, 44f).apply { textAlign = Paint.Align.RIGHT }; c.drawText(chapter, W - 48f, UI + 96f, tag); val tw = tag.measureText(chapter)
        if (chapter.isNotEmpty()) c.drawRect(W - 72f - tw, UI + 44f, W - 69f - tw, UI + 110f, paint(0xFF3A4756.toInt()))
        val t = paint(Color.argb((255 * o).toInt(), 240, 244, 247), body, 42f).apply { textAlign = Paint.Align.RIGHT }
        while (t.measureText(text) > W - 150f - tw) t.textSize -= 1f
        c.drawText(text, W - 96f - tw, UI + 92f + 14f * (1 - o), t)
    }
    private val dot = Canvas(Bitmap.createBitmap(1, 1, Bitmap.Config.ARGB_8888))
    private fun frame() {
        nano += 1_000_000_000L / FPS; loop.idleFor(Duration.ofNanos(1_000_000_000L / FPS))
        press += ((if (pressed) 1f else 0f) - press) * 0.5f
        if (!stills && System.getenv("LESSON") != "count" && n in mine) { compose(); buf.rewind(); frameBmp.copyPixelsToBuffer(buf); enc!!.outputStream.write(buf.array()) }
        else a.window.decorView.draw(dot) // الواجهة ترتب أماكنها وقت الرسم، فنرسم لنقطة وحدة
        n++
    }
    private fun snapStill() { if (stills) { compose(); File(out, "s%02d.jpg".format(shot++)).outputStream().use { frameBmp.compress(Bitmap.CompressFormat.JPEG, 88, it) } } }
    private fun wait(s: Float) = repeat((s * FPS).toInt()) { frame() }
    private fun chap(t: String) { marks.put(org.json.JSONObject().put("at", n / FPS.toDouble()).put("title", t).put("text", "")); chapter = t }
    /** جملة شرح: وقتها على قد طولها حتى تنقرا براحة. */
    private fun say(t: String, more: Float = 0f) { snapStill(); text = t; textAt = n; if (marks.length() > 0) marks.getJSONObject(marks.length() - 1).let { if (it.getString("text").isEmpty()) it.put("text", t) }; wait(0.9f + t.length * 0.045f + more) }
    private fun ease(x: Float) = x * x * (3 - 2 * x)
    private fun cam(z: Float, x: Float = 960f, y: Float = 465f, s: Float = 0.7f) {
        val hw = W / 2f / z; val hh = UI / 2f / z; val tx = x.coerceIn(hw, W - hw); val ty = y.coerceIn(hh, UI - hh); val (a0, b0, c0) = Triple(zoom, zx, zy); val k = (s * FPS).toInt()
        for (i in 1..k) { val e = ease(i / k.toFloat()); zoom = a0 + (z - a0) * e; zx = b0 + (tx - b0) * e; zy = c0 + (ty - c0) * e; frame() }
    }
    private fun send(k: Int) { val m = MotionEvent.obtain(t0, SystemClock.uptimeMillis(), k, cx, cy, 0.7f, 1f, 0, 1f, 1f, 0, 0); a.window.decorView.dispatchTouchEvent(m); m.recycle() }
    private fun glide(x: Float, y: Float) { cursor = true; val (a0, b0) = cx to cy; val d = hypot(x - a0, y - b0); val k = (6 + d / 75f).toInt().coerceAtMost(24); for (i in 1..k) { val e = ease(i / k.toFloat()); cx = a0 + (x - a0) * e; cy = b0 + (y - b0) * e; frame() } }
    private fun down() { t0 = SystemClock.uptimeMillis(); pressed = true; send(MotionEvent.ACTION_DOWN); sounds += "tap $n" }
    private fun up() { send(MotionEvent.ACTION_UP); pressed = false; repeat(4) { frame() } }
    private fun tapAt(x: Float, y: Float) { glide(x, y); wait(0.15f); down(); repeat(3) { frame() }; up() }
    private fun find(label: String, k: Int = 0) = buttons(a).filter { it.first == label && it.second.boundsInWindow.width > 1 }.getOrNull(k)?.second?.boundsInWindow ?: throw AssertionError("ماكو زر «$label»: ${buttons(a).map { it.first }}")
    private fun has(label: String) = buttons(a).any { it.first == label && it.second.boundsInWindow.width > 1 }
    private fun tap(label: String, k: Int = 0, show: Boolean = false) { val b = find(label, k); if (show) { ring = RectF(b.left, b.top, b.right, b.bottom); ringAt = n }; tapAt(b.center.x, b.center.y); ring = null; repeat(5) { frame() } }
    private fun byDesc(d: String) = roots(a.window.decorView).flatMap { all(it.semanticsOwner.rootSemanticsNode) }.firstOrNull { d in it.config.getOrNull(SemanticsProperties.ContentDescription).orEmpty() }?.boundsInWindow ?: throw AssertionError("ماكو «$d»")
    private fun focus(label: String) { val b = find(label); ring = RectF(b.left, b.top, b.right, b.bottom); ringAt = n; glide(b.center.x, b.center.y) }
    private fun at(x: Float, y: Float): Pair<Float, Float> { val c = byDesc("لوحة الرسم"); val (u, v) = st.view.toScreen(x, y); return c.left + u to c.top + v }
    /** يرسم بالإصبع على خط ناعم يمر بالنقاط (بإحداثيات الورقة). */
    private fun trace(pts: List<Pair<Float, Float>>, sec: Float, closed: Boolean = false) {
        val q = if (closed) pts + pts[0] else pts; fun g(i: Int) = if (closed) pts[(i + pts.size) % pts.size] else q[i.coerceIn(0, q.size - 1)]
        val curve = (0 until q.size - 1).flatMap { i -> val (p0, p1, p2, p3) = listOf(g(i - 1), g(i), g(i + 1), g(i + 2)); (0 until 24).map { val t = it / 24f; fun c(a: Float, b: Float, c: Float, d: Float) = 0.5f * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t * t * t)
            c(p0.first, p1.first, p2.first, p3.first) to c(p0.second, p1.second, p2.second, p3.second) } } + q.last()
        val len = curve.zipWithNext { u, v -> hypot(u.first - v.first, u.second - v.second) }.runningFold(0f, Float::plus); val s = curve.map { at(it.first, it.second) }
        glide(s[0].first, s[0].second); down(); val k = (sec * FPS).toInt(); var j = 0; sounds += "draw $n $k"
        for (i in 1..k) { val w = len.last() * (i / k.toFloat()).let { x -> x * 0.75f + ease(x) * 0.25f }; val from = j; while (j < len.size - 1 && len[j + 1] <= w) j++
            for (m in from + 1..j) { cx = s[m].first; cy = s[m].second; send(MotionEvent.ACTION_MOVE) }; frame() }
        cx = s.last().first; cy = s.last().second; send(MotionEvent.ACTION_MOVE); frame(); up()
    }
    private fun oval(x: Float, y: Float, rx: Float, ry: Float) = (0 until 12).map { val t = it * PI.toFloat() / 6; x + rx * cos(t) to y + ry * sin(t) }
    private fun tapDesc(d: String, show: Boolean = true) { val b = byDesc(d); if (show) { ring = RectF(b.left, b.top, b.right, b.bottom); ringAt = n }; tapAt(b.center.x, b.center.y); ring = null; repeat(6) { frame() } }
    private fun sliders() = roots(a.window.decorView).flatMap { all(it.semanticsOwner.rootSemanticsNode) }.filter { it.config.getOrNull(SemanticsActions.SetProgress) != null && it.boundsInWindow.let { b -> b.left > 360 && b.width > 1 } }.sortedBy { it.boundsInWindow.top }
    /** اللون بالمساطر الثلاث: لمس وسحب حقيقي لحد ما توصل القيمة، مثل ما يسوي المستخدم. */
    private fun colour(c: Int) {
        val hsv = FloatArray(3).also { Color.colorToHSV(c, it) }
        for (i in listOf(2, 1, 0)) {
            if (i == 0 && hsv[1] < 0.02f) continue
            slide({ sliders()[i] }, if (i == 0) hsv[0] else hsv[i])
        }
        println("LAB لون ${"%06X".format(c and 0xFFFFFF)} طلع ${"%06X".format(st.color and 0xFFFFFF)}")
    }
    private fun slide(node: () -> androidx.compose.ui.semantics.SemanticsNode, goal: Float) {
        fun info() = node().config[SemanticsProperties.ProgressBarRangeInfo]
        val b = node().boundsInWindow; val r = info().range; val span = r.endInclusive - r.start
        fun px(v: Float) = b.right - 24f - (b.width - 48f) * (v - r.start) / span
        glide(px(info().current), b.center.y); down(); drag((px(goal) + cx) / 2, b.center.y, 0.15f)
        for (k in 0 until 20) { val e = (goal - info().current) / span; if (abs(e) < 0.006f) break; cx = (cx - e * b.width * 0.8f).coerceIn(b.left - 30f, b.right + 30f); send(MotionEvent.ACTION_MOVE); frame() }
        up()
    }
    /** يسحب الشريط لحد ما يبين الزر كامل، ويضغطه. */
    private fun reach(label: String, anchor: String) {
        for (k in 0 until 8) {
            val a0 = find(anchor); val b = buttons(a).filter { it.first == label }.map { it.second }.firstOrNull { it.boundsInWindow.width > it.size.width * 0.8f }
            if (b != null) { tap(label, show = true); return }
            glide(a0.center.x - 40f, a0.center.y); down(); drag(cx + 190f, cy, 0.35f); up(); wait(0.2f)
        }
        throw AssertionError("ما وصلت «$label»")
    }

    @Test fun film() {
        val mode = System.getenv("LESSON"); assumeTrue(if (partOf == null) mode == "stills" || mode == "count" else mode == "video")
        com.risha.studio.ui.ThemePrefs.mode = 2; PlayClock.now = { nano }
        p = Project.create("راس الثعلب", 1280, 720, 24, 40, File(ctx.filesDir, "fox.risha")); p.exec(cmd("set_doc", "background" to 0xFF1D3A40L))
        a = screen { WorkspaceScreen(p, ProjectStore(ctx)) {} }; spin(700); st = PadDriver::class.java.getDeclaredField("st").apply { isAccessible = true }.get(Pad.user) as WorkState
        try { script(); snapStill() } catch (e: Throwable) { snapStill(); throw e }
        p.save(); File(p.file!!.path).copyTo(File(out, "fox.risha"), true); if (mode == "count" || stills) File(out, "total.txt").writeText("$n")
        File(out, "chapters.json").writeText(marks.toString(1)); File(out, "sounds.txt").writeText(sounds.joinToString("\n")); println("LAB إطارات $n = ${n / FPS} ثانية")
        if (enc != null) { enc!!.outputStream.close(); enc!!.waitFor(); println("LAB ${File(out, "ff${part[0]}.log").readText().take(300)}") }
    }

    private val dark = 0xFF2B1710.toInt()
    private fun script() {
        chap("الشاشة"); say("أهلاً بيك بريشة. هذا الدرس كله من التطبيق نفسه، خطوة خطوة.")
        focus("رسم"); say("فوگ تلگى ثلاث أوضاع: رسم، عظام، تحريك. كل وضع تطلع أدواته يمه."); ring = null
        focus("الطبقات".takeIf { has(it) } ?: "فرشاة"); say("كل أداة مكتوب اسمها جواها. اضغطها وتشتغل."); ring = null
        focus("5"); say("وجوه الخط الزمني: كل مربع إطار، والحركة تنحفظ عليه."); ring = null

        chap("اللون"); say("نبدي بأداة «تعبئة لاسو»: ترسم حدود الشكل وهي تعبيه.", -1f); tap("تعبئة لاسو", show = true)
        pick("برتقالي", 0xFFE8752A.toInt(), "هسه اللون: نفتح الألوان ونختار برتقالي.")

        chap("الأذنين"); mirror(true); say("شغلنا «تناظر»: ترسم جهة، والجهة الثانية تنرسم وحدها.")
        trace(listOf(735f to 262f, 760f to 175f, 800f to 92f, 828f to 78f, 846f to 112f, 858f to 200f, 852f to 300f, 790f to 320f), 2.6f, true); wait(0.3f)
        pick("برتقالي", 0xFF5A2A18.toInt(), "لون غامق للأذن من جوه.")
        trace(listOf(772f to 262f, 788f to 190f, 815f to 128f, 830f to 160f, 836f to 230f, 830f to 286f), 1.8f, true); say("هاي الأذنين خلصت.", -0.5f)

        chap("الراس"); say("كل جزء يتحرك لوحده نحطه بطبقة وحده. افتح «الطبقات» واضغط «طبقة جديدة»."); layer()
        pick("برتقالي", 0xFFF0852D.toInt(), "نرجع للبرتقالي ونرسم نص الراس.")
        trace(listOf(636f to 214f, 720f to 222f, 806f to 268f, 852f to 345f, 884f to 424f, 812f to 452f, 748f to 520f, 636f to 588f), 3.2f, true)
        say("النص الثاني انرسم بالمراية."); pick("أبيض", 0xFFFFF6EA.toInt(), "والخدود لون فاتح.")
        trace(listOf(662f to 440f, 716f to 392f, 790f to 402f, 872f to 426f, 806f to 450f, 744f to 514f, 637f to 582f, 637f to 470f), 2.4f, true)
        pick("بني", dark, "الخشم والحلگ بلون غامق."); trace(listOf(634f to 486f, 664f to 488f, 672f to 502f, 634f to 526f), 1.2f, true)
        tap("فرشاة", show = true); say("نرجع للفرشاة، ونرسم الابتسامة بخط واحد."); trace(listOf(641f to 524f, 646f to 542f, 672f to 552f, 700f to 540f), 1.1f)
        trace(listOf(684f to 292f, 722f to 270f, 764f to 282f), 0.9f); say("وحاجبين حتى تصير للوجه شخصية.")

        chap("العيون"); say("العيون بطبقة لوحدها حتى ترمش بعدين."); layer(); tap("تعبئة لاسو")
        pick("أبيض", -1, "بياض العين."); trace(oval(726f, 372f, 34f, 42f), 1.4f, true); pick("بني", 0xFF1E120C.toInt(), "والبؤبؤ."); trace(oval(716f, 378f, 19f, 25f), 1.1f, true)
        pick("أبيض", -1, "ولمعة صغيرة تنطي حياة."); trace(oval(709f, 367f, 6f, 7f), 0.7f, true); mirror(false); say("الرسم خلص. الراس بثلاث طبقات: أذنين، راس، عيون.")

        bones(); move(); blink(); turn(); finish()
    }
    private fun closePanel() { val b = runCatching { byDesc("إغلاق") }.getOrNull() ?: return; tapAt(b.center.x, b.center.y); wait(0.25f) }
    private fun layer() { tap("الطبقات", show = true); wait(0.4f); tap("طبقة جديدة", show = true); wait(0.6f); closePanel() }
    private fun mirror(on: Boolean) { tap(if (on) "↔" else "بدون", if (on) 0 else 1, show = true) }
    private fun pick(family: String, c: Int, t: String) { say(t, -0.6f); tapDesc("اللون الحالي"); wait(0.35f); colour(c); snapStill(); wait(0.4f); closePanel() }
    private fun useLayer(i: Int) { tap("الطبقات"); wait(0.3f); down("طبقة $i"); val b = buttons(a).first { it.first.startsWith("طبقة $i") && it.second.boundsInWindow.left > 360 }.second.boundsInWindow; tapAt(b.right - 60f, b.top + 24f)
        if (st.layer?.name != "طبقة $i") throw AssertionError("الطبقة المختارة ${st.layer?.name} مو $i"); wait(0.4f); closePanel() }
    private fun bone(x0: Float, y0: Float, x1: Float, y1: Float) { val (u, v) = at(x0, y0); val (q, w) = at(x1, y1); glide(u, v); wait(0.15f); down(); drag(q, w, 0.8f); up(); wait(0.3f) }
    private fun drag(x: Float, y: Float, sec: Float) { val (u, v) = cx to cy; val k = (sec * FPS).toInt(); for (i in 1..k) { val e = ease(i / k.toFloat()); cx = u + (x - u) * e; cy = v + (y - v) * e; send(MotionEvent.ACTION_MOVE); frame() } }
    private fun tree(name: String) { val b = buttons(a).first { it.first.startsWith(name) && it.second.boundsInWindow.left > 360 }.second.boundsInWindow; tapAt(b.right - 90f, b.center.y); wait(0.3f) }
    private fun toFrame(f: Int) { tap("$f"); wait(0.2f) }
    private fun tip(k: Int): Pair<Float, Float> { val id = p.summary.bones[k].id; val t = st.boneTips().first { it.first == id }; return t.second to t.third }
    /** يمسك طرف العظمة ويسحبه لمكان جديد. */
    private fun pose(k: Int, x: Float, y: Float, sec: Float = 0.8f) { val (u, v) = tip(k).let { at(it.first, it.second + 14f) }; val (q, w) = at(x, y); glide(u, v); wait(0.12f); down(); drag(q, w, sec); up(); wait(0.2f) }
    private fun play(sec: Float) { tap("تشغيل", show = true); wait(sec); tap("إيقاف") }
    private fun bones() {
        chap("العظام"); say("هسه نبدل للوضع الثاني: «عظام».", -0.6f); tap("عظام", show = true)
        say("أداة «إضافة عظمة»: اسحب من أسفل الراس لفوگ.", -0.4f); tap("إضافة عظمة", show = true); bone(640f, 580f, 640f, 400f)
        say("هاي عظمة الراس. هسه عظمة لكل أذن، من جذرها لطرفها.", -0.5f); bone(822f, 290f, 822f, 110f)
        say("قبل الأذن الثانية نختار عظمة الراس من «الهيكل»، حتى تصير هي الأم.", -0.6f)
        tap("الهيكل", show = true); wait(0.5f); tree("عظمة 1"); snapStill(); closePanel(); bone(458f, 290f, 458f, 110f); wait(0.4f)
        chap("الربط"); say("الأذنين: نختار طبقتهن ونضغط «ربط مرن للطبقة»، والعظام تثنيهن.", -0.8f); useLayer(1); reach("ربط مرن للطبقة", "ربط مرن للطبقة")
        say("الوجه والعيون ما ينثنون، فنثبتهم بعظمة الراس.", -0.6f); tap("الهيكل"); wait(0.4f); tree("عظمة 1"); closePanel()
        useLayer(2); reach("تثبيت الطبقة بالعظمة", "ربط مرن للطبقة"); snapStill(); useLayer(3); reach("تثبيت الطبقة بالعظمة", "ربط مرن للطبقة"); say("خلص الربط. كل شي صار يمشي ويا عظمته.")
    }
    private fun move() {
        chap("التحريك"); say("الوضع الثالث: «تحريك». اختار إطار، واسحب العظمة، والمفتاح ينحفظ وحده.", -0.6f); tap("تحريك", show = true)
        toFrame(1); pose(0, 676f, 402f); say("الإطار ١: الراس مايل يمين.", -0.6f)
        toFrame(20); pose(0, 604f, 402f); say("الإطار ٢٠: مايل يسار.", -0.6f)
        toFrame(40); pose(0, 676f, 402f); say("والإطار الأخير مثل الأول، حتى الحركة تدور بلا قطعة.", -0.4f); play(3.4f)
        say("هسه الأذن: ثلاث مفاتيح قريبة تسوي هزة سريعة.", -0.6f)
        toFrame(6); tip(1).let { pose(1, it.first + 2f, it.second + 2f, 0.3f) }; toFrame(9); tip(1).let { pose(1, it.first + 66f, it.second + 34f, 0.5f) }; toFrame(12); tip(1).let { pose(1, it.first - 62f, it.second - 26f, 0.5f) }; snapStill(); play(3.4f)
    }
    private fun blink() {
        chap("الرمشة"); say("الرمشة رسم فريم بفريم: نرجع لوضع «رسم» وطبقة العيون.", -0.6f); tap("رسم", show = true); useLayer(3)
        say("عند الإطار ٢٩ ننسخ خلية العين المفتوحة، حتى ترجع تفتح.", -0.6f); toFrame(29); tapDesc("نسخ الخلية")
        say("وعند الإطار ٢٦ خلية جديدة فارغة، ونرسم بيها العين مغمضة.", -0.6f); toFrame(26); tapDesc("خلية رسم جديدة"); tap("فرشاة"); pick("", 0xFF1E120C.toInt(), "خط الجفن غامق، ونص العين والمراية تكمل."); mirror(true)
        trace(listOf(694f to 372f, 712f to 388f, 738f to 390f, 762f to 374f), 0.8f); mirror(false); snapStill(); play(3.4f)
    }
    private fun turn() {
        chap("لفّة الراس"); say("آخر شي الأحلى: الراس يلف كأنه مجسم.", -0.6f); tap("تحريك"); toFrame(1); tap("ميزات ريشة", show = true); wait(0.5f)
        down("لفّة راس مجسمة"); buttons(a).first { it.first.startsWith("لفّة راس مجسمة") }.second.boundsInWindow.let { tapAt(it.center.x, it.center.y) }; wait(0.5f)
        say("نختار الطبقات الثلاث: الأذنين والراس والعيون.", -0.6f); down("طبقة 1"); for (l in listOf("طبقة 3", "طبقة 2", "طبقة 1")) { val b = buttons(a).first { it.first == l && it.second.boundsInWindow.width > 1 }.second.boundsInWindow; tapAt(b.center.x, b.center.y); wait(0.15f) }; snapStill()
        say("ونضغط «بعصا تحكم»، فتطلع عصا على اللوحة تلف الراس.", -0.5f); down("بعصا تحكم"); tap("بعصا تحكم", show = true); wait(0.4f); closePanel(); wait(0.3f); snapStill()
        say("حرك العصا والراس يلف. وعند كل إطار مكانها ينحفظ.", -0.7f)
        toFrame(1); stick(0f, 0f, 0.3f); toFrame(10); stick(0.6f, -0.1f); toFrame(20); stick(0f, 0.35f); toFrame(30); stick(-0.6f, -0.1f); toFrame(40); stick(0f, 0f); snapStill()
    }
    /** ينزل بالقائمة لحد ما يبين السطر كامل. */
    private fun down(label: String) { for (k in 0 until 10) { val b = buttons(a).firstOrNull { it.first.startsWith(label) && it.second.boundsInWindow.let { r -> r.width > 1 && r.left > 360 } }?.second; if (b != null && (b.boundsInWindow.height > b.size.height * 0.9f || b.boundsInWindow.height > 90f)) return; glide(590f, 730f); down(); drag(590f, 560f, 0.35f); up(); wait(0.25f) }; throw AssertionError("ما وصلت «$label»") }
    private fun stick(x: Float, y: Float, sec: Float = 0.7f) {
        val c = st.cachedControllers().last { it.visible && it.kind != "bone" }; val v = byDesc("لوحة الرسم"); val r = c.radius * a.resources.displayMetrics.density * (465f / 600f).coerceIn(0.6f, 1f); val ox = v.left + c.ux * v.width; val oy = v.top + c.uy * v.height
        glide(ox + c.x * (r - 10f), oy + c.y * (r - 10f)); wait(0.1f); down(); drag(ox + x * (r - 10f), oy + y * (r - 10f), sec); up(); wait(0.2f)
    }
    private fun finish() {
        chap("النتيجة"); say("نطفي ظهور العظام والعصي ونشوف الشغل.", -0.8f); tap("العظام"); tap("العصي"); tap("تشغيل"); cam(1.55f, 1138f, 530f); text = "هاي نتيجة شغلك: راس ثعلب يميل ويلف ويرمش ويهز أذنه."; textAt = n; wait(5.2f); snapStill(); cam(1f); tap("إيقاف")
        focus("تصدير"); say("من «تصدير» تطلعه فيديو أو صورة متحركة. هسه دورك، ارسم شخصيتك أنت.", 1f); ring = null; wait(0.6f)
    }
}

@Config(sdk = [35], qualifiers = "w960dp-h465dp-land-xhdpi") class LessonPart1 : LessonVideo() { override val partOf = "1/3" }
@Config(sdk = [35], qualifiers = "w960dp-h465dp-land-xhdpi") class LessonPart2 : LessonVideo() { override val partOf = "2/3" }
@Config(sdk = [35], qualifiers = "w960dp-h465dp-land-xhdpi") class LessonPart3 : LessonVideo() { override val partOf = "3/3" }
