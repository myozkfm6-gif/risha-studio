package com.risha.studio

import android.graphics.Bitmap
import android.graphics.Canvas
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import com.risha.studio.engine.Native
import com.risha.studio.engine.Project
import com.risha.studio.engine.obj
import com.risha.studio.live.*
import com.risha.studio.ui.RishaTheme
import com.risha.studio.workspace.*
import org.junit.Assert.*
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.min

/** النقل الحي: الاختبارات الإجبارية من وثيقة الميزة، على شخصيات حقيقية ومحرك حقيقي. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w891dp-h411dp-land-xxhdpi")
class LiveStageTests {
    private val ctx get() = RuntimeEnvironment.getApplication()
    private val shots = System.getProperty("shot.dir")?.let { File(it).apply { mkdirs() } }
    private val main get() = Shadows.shadowOf(android.os.Looper.getMainLooper())
    @Before fun up() { Native.load() }

    private fun rig(name: String) = Project.openBytes(ctx.assets.open("examples/$name").readBytes(), null).first
    private fun save(b: Bitmap, name: String) { shots?.let { d -> File(d, name).outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 100, it) } } }
    private fun until(what: String, ok: () -> Boolean) { val t = System.currentTimeMillis(); while (!ok()) { main.idle(); Thread.sleep(8); assertTrue(what, System.currentTimeMillis() - t < 20_000) } }
    /** مسرح جاهز ورسمة الأصل وصلت. */
    private fun stage(p: Project, w: Int = 900, h: Int = 600): LiveStage {
        val st = WorkState(p); st.mode = Mode.Animate
        val ls = LiveStage(st); ls.resized(androidx.compose.ui.unit.IntSize(w, h))
        ls.open(sceneCharacters(p).takeIf { it.size > 1 }?.first()?.first)
        assertNull(ls.master.problem); until("الأصل ينرسم") { ls.master.sprite != null }
        return ls
    }
    private fun fresh(ls: LiveStage) { val id = ls.master.sprite!!.id; ls.master.kick(); until("الأصل يتحدث") { ls.master.sprite!!.id > id } }
    private fun see(ls: LiveStage, w: Int = 900, h: Int = 600): Bitmap = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888).also { ls.draw(Canvas(it), w.toFloat(), h.toFloat()) }
    private fun px(b: Bitmap) = IntArray(b.width * b.height).also { b.getPixels(it, 0, b.width, 0, 0, b.width, b.height) }

    @Test fun rowsOfSixThenBehindWithoutOverlap() {
        for (wide in listOf(0.2f, 0.6f, 1.8f)) {
            val six = StageSetup(count = 6).slots(wide)
            assertEquals("ست بصف واحد", 1, six.map { it[1] }.distinct().size)
            val gaps = six.zipWithNext { a, b -> b[0] - a[0] }; gaps.forEach { assertEquals(gaps[0], it, 1e-4f) }
            assertTrue("ما يتداخلون", gaps[0] > wide)
            assertEquals("الصف بالوسط", 0f, six.sumOf { it[0].toDouble() }.toFloat(), 1e-3f)
            val seven = StageSetup(count = 7).slots(wide)
            assertEquals(2, seven.map { it[1] }.distinct().size); assertTrue("السابع ورا", seven[6][1] < seven[0][1])
            assertEquals(4, StageSetup(count = 20).slots(wide).map { it[1] }.distinct().size)
            for (n in listOf(13, 40)) for (a in listOf(0f, 37f, 90f)) { val s = StageSetup(count = n, angle = a).slots(wide)
                for (i in s.indices) for (k in 0 until i) assertTrue(hypot(s[i][0] - s[k][0], s[i][1] - s[k][1]) > wide * 0.99f) }
        }
        assertEquals(3, StageSetup(count = 9, perRow = 3).slots(1f).map { it[1] }.distinct().size)
        assertEquals("العمق: وحدة ورا الثانية", 1, StageSetup(count = 4, angle = 90f).slots(1f).map { Math.round(it[0] * 100) }.distinct().size)
    }

    @Test fun cameraOrbitsZoomsPansAndFlies() {
        val c = Cam(); val l = Lens(c, 900f, 600f); val mid = l.point(c.tx, c.ty, c.tz)!!
        assertEquals(450f, mid[0], 0.01f); assertEquals(300f, mid[1], 0.01f)
        // لفة كاملة ترجع لنفس المكان، والبعد ثابت
        var o = c; repeat(1000) { o = o.drag((2 * Math.PI).toFloat() / 1000 / Cam.TURN, 0f, false); assertEquals(4f, hypot(hypot(o.ex - o.tx, o.ey - o.ty), o.ez - o.tz), 1e-3f) }
        assertEquals(c.ex, o.ex, 0.02f); assertEquals(c.ez, o.ez, 0.02f)
        assertTrue("سحب عمودي = ارتفاع", c.drag(0f, 100f, false).ey > c.ey)
        assertEquals(2f, c.zoom(2f, false).dist, 1e-4f)
        // التحريك بإصبعين: النقطة الي جوا الأصابع تمشي وياهم بالضبط
        for (cam in listOf(c, c.copy(yaw = 1.1f, pitch = 0.7f))) { val q = Lens(cam.pan(80f, -30f, l.focal), 900f, 600f).point(cam.tx, cam.ty, cam.tz)!!; assertEquals(530f, q[0], 0.6f); assertEquals(270f, q[1], 0.6f) }
        // الحرة: العين تبقى بمكانها وهي تلتفت، والتكبير يمشيها لگدام
        val f = c.drag(120f, 40f, true); assertEquals(c.ex, f.ex, 1e-3f); assertEquals(c.ey, f.ey, 1e-3f); assertEquals(c.ez, f.ez, 1e-3f); assertNotEquals(c.yaw, f.yaw)
        assertTrue(c.zoom(1.5f, true).ez < c.ez)
        // أي إيماءة مجنونة ما تطيّح الكاميرا جوه الأرض ولا تخرب الأرقام
        val r = java.util.Random(4); for (fly in listOf(false, true)) { var x = c; repeat(4000) {
            x = when (r.nextInt(4)) { 0 -> x.drag(r.nextFloat() * 800 - 400, r.nextFloat() * 800 - 400, fly); 1 -> x.zoom(r.nextFloat() * 3, fly); 2 -> x.pan(r.nextFloat() * 400 - 200, r.nextFloat() * 400 - 200, l.focal); else -> x.walk(r.nextFloat() * 4 - 2, r.nextFloat() * 4 - 2) }.safe(fly)
            assertTrue("$x", x.ey >= Cam.EYE_LOW - 2e-3f && listOf(x.ex, x.ey, x.ez, x.yaw).all { v -> v.isFinite() } && x.dist in Cam.MIN_DIST..Cam.MAX_DIST) } }
    }

    @Test fun cameraShowsEveryoneFromEverySide() {
        for (n in listOf(1, 6, 7, 24)) for (a in listOf(0.6f, 1.6f)) for ((yaw, pitch) in listOf(0f to 0.16f, 1.57f to 0.05f, 3.14f to 0.05f, 0f to Cam.TOP, 0.65f to 0.42f)) {
            val s = StageSetup(count = n); val b = Body(0f, 0f, 1f, 0.5f); val w = 600f * a; val l = Lens(s.look(yaw, pitch, b.wide, a), w, 600f); val q = FloatArray(12)
            for (p in s.slots(b.wide)) { b.quad(l, p, floatArrayOf(-0.25f, -1f, 0.25f, 0f), true, q); for (k in 0..3) { assertTrue(q[k * 3 + 2] > 0f); assertTrue("$n $a $yaw $pitch ${l.sx(q, k * 3)}", l.sx(q, k * 3) in -2f..w + 2f && l.sy(q, k * 3) in -2f..602f) } }
        }
    }

    @Test fun setupSurvivesTheProjectAndBadData() {
        val s = StageSetup(count = 9, perRow = 4, gap = 2f, angle = 30f, floor = 3, cam = Cam(1f, 2f, 3f, 0.4f, 0.5f, 6f), views = listOf("1" to Cam(yaw = 1f)))
        assertEquals(s, StageSetup.of(s.toJson().toString()))
        for (bad in listOf(null, "", "x", "{}", "[]", "{\"count\":-5,\"gap\":\"NaN\",\"cam\":[1],\"views\":3}")) assertTrue(StageSetup.of(bad).count >= 1)
    }

    /** أهم شي: أي عظمة تتحرك بالأصل، كل النسخ تتحرك نفس الحركة بنفس اللحظة. */
    @Test fun everyBoneMovesAllCopiesTogether() {
        for (file in listOf("fox.risha", "set_moho_tony.risha")) {
            val p = rig(file); val ls = stage(p); val st = ls.st
            ls.add(5); assertEquals(6, ls.set.count)
            // كاميرا بعيدة ومستوية حتى ست النسخ يطلعون بنفس الحجم تقريباً
            ls.set = ls.set.copy(grid = false, shadow = false, floor = 4)
            repeat(400) { ls.step(0.05f) }
            fresh(ls); val before = px(see(ls))
            save(see(ls), "live_${file.substringBefore('.')}_6.png")
            val roles = p.query("bone_roles", obj()).let { r -> val a = r as org.json.JSONArray; (0 until a.length()).associate { a.getJSONObject(it).let { o -> o.getString("role") to p.summary.bones.first { b -> b.name == o.getString("name") }.id } } }
            val parts = listOf("arm", "leg", "head", "body").mapNotNull { k -> roles.entries.firstOrNull { it.key.contains(k) || k == "body" && it.key == "chest" }?.let { k to it.value } }
            assertTrue("$file ${roles.keys}", parts.size >= 3)
            for ((part, bone) in parts) {
                val b = st.project.bones(0f); val o = (0 until b[0].toInt()).first { b[1 + it * 8].toLong() == bone } * 8 + 1
                p.begin(); p.call("pose", obj("frame" to 0f, "bone" to bone, "x" to b[o + 1] + (b[o + 4] - b[o + 2]), "y" to b[o + 2] - (b[o + 3] - b[o + 1]), "mode" to "rotate", "setup" to false), touch = false); st.live()
                fresh(ls); val now = see(ls); if (part == "arm") save(now, "live_${file.substringBefore('.')}_arm.png")
                val a = px(now); val cols = BooleanArray(900) { x -> (0 until 600).any { y -> a[y * 900 + x] != before[y * 900 + x] } }
                // كل نسخة إلها عمود بالشاشة: لازم يصير تغيير بكل وحدة منهم
                val l = Lens(ls.cam, 900f, 600f); val slots = ls.set.slots(ls.wide)
                for ((i, s) in slots.withIndex()) { val x = l.point(s[0], 0.5f, s[1])!![0]; val half = abs(l.point(slots[1][0], 0.5f, slots[1][1])!![0] - l.point(slots[0][0], 0.5f, slots[0][1])!![0]) / 2
                    val r = (x - half).toInt().coerceAtLeast(0)..(x + half).toInt().coerceAtMost(899)
                    assertTrue("$file $part: النسخة ${i + 1} ما تحركت", r.any { cols[it] }) }
                p.rollback()
            }
            ls.close(); p.close()
        }
    }

    @Test fun hidingBonesOnlyHidesTheLines() {
        val p = rig("fox.risha"); val st = WorkState(p); st.mode = Mode.Animate; val ctl = ToolController(st)
        val bones = p.summary.bones.size; st.view = View(0f, 0f, 1f)
        val b = p.bones(0f); val k = (0 until b[0].toInt()).maxByOrNull { i -> hypot(b[1 + i * 8 + 3] - b[1 + i * 8 + 1], b[1 + i * 8 + 4] - b[1 + i * 8 + 2]) }!! * 8 + 1
        for (show in listOf(false, true)) {
            st.showBones = show; val was = p.drawList(0f)
            assertTrue(ctl.down(b[k + 3], b[k + 4], 1f, false)); ctl.move(b[k + 3] + 90f, b[k + 4] + 90f, 1f); ctl.up()
            assertFalse("العظام مخفية=${!show}: لازم تبقى تتحرك", was.contentEquals(p.drawList(0f)))
            assertEquals(bones, p.summary.bones.size); p.undo(); assertTrue(was.contentEquals(p.drawList(0f)))
        }
        p.close()
    }

    @Test fun recordsTheMovingCrowdAndPauses() {
        val p = rig("fox.risha"); val ls = stage(p); ls.add(6); repeat(400) { ls.step(0.05f) }; fresh(ls)
        val seen = java.util.Collections.synchronizedList(ArrayList<Pair<Long, Int>>()); val ended = CountDownLatch(1); var result: Result<Int>? = null; var finished = false; var keep: Bitmap? = null
        val sink = object : FrameSink {
            override fun frame(b: Bitmap, us: Long) { seen += us to px(b).contentHashCode(); keep = b }
            override fun finish() { finished = true }
            override fun cancel() { fail("انلغى") }
        }
        val (w, h) = ls.videoSize(); assertTrue(w % 2 == 0 && h % 2 == 0 && min(w, h) == 720)
        ls.record(w, h, sink) { result = it; ended.countDown() }
        val bone = p.summary.bones.last().id
        repeat(12) { i -> p.call("pose", obj("frame" to 0f, "bone" to bone, "x" to 100f + i * 60, "y" to 80f + i * 40, "mode" to "rotate", "setup" to false), touch = false); ls.master.kick(); ls.move(ls.goal.drag(12f, 0f, false)); ls.step(0.05f); until("إطار") { seen.size > i + 1 }; Thread.sleep(20) }
        assertTrue("الحركة لازم تبين بالفيديو", seen.map { it.second }.distinct().size >= 8)
        ls.rec!!.pause(true); Thread.sleep(150); val n = seen.size; val at = ls.rec!!.us; Thread.sleep(400); assertEquals("متوقف", n, seen.size); assertEquals(at, ls.rec!!.us)
        ls.rec!!.pause(false); until("كمّل") { seen.size > n + 2 }
        seen.zipWithNext { a, b -> assertTrue("الوقت يمشي لگدام وبلا فجوة", b.first > a.first) }
        assertTrue("وقت التوقيف ما ينحسب", seen[n].first - seen[n - 1].first < 350_000)
        keep?.let { save(it.copy(Bitmap.Config.ARGB_8888, false), "live_rec.png") }
        ls.stopRecording(); until("ينتهي") { ended.count == 0L }; assertTrue(finished && result!!.isSuccess); assertNull(ls.rec)
        ls.close(); p.close()
    }

    @Test fun closingLosesNothingAndSettingsComeBack() {
        val f = File(ctx.cacheDir, "live.risha"); val p = rig("fox.risha"); p.save(f)
        val bones = p.summary.bones.size; val layers = p.summary.layers.size; val art = p.drawList(0f)
        val ls = stage(p); ls.close(); assertFalse("فتح وسد ما يغير المشروع", p.summary.dirty)
        val l2 = stage(p); l2.add(7); l2.keepView(); l2.move(l2.goal.drag(200f, 60f, false)); l2.close()
        assertTrue(p.summary.dirty); p.save(f); p.close()
        val q = Project.open(f).first; assertEquals(bones, q.summary.bones.size); assertEquals(layers, q.summary.layers.size); assertTrue(art.contentEquals(q.drawList(0f)))
        val l3 = stage(q); assertEquals(8, l3.set.count); assertEquals(1, l3.set.views.size); assertEquals(l2.goal, l3.goal); l3.close(); q.close()
    }

    private fun screen(name: String, q: String) {
        RuntimeEnvironment.setQualifiers(q)
        val p = rig("fox.risha"); val st = WorkState(p); val was = st.view; val act = Robolectric.buildActivity(ComponentActivity::class.java).setup().get()
        var on by androidx.compose.runtime.mutableStateOf(true); val ctl = ToolController(st)
        act.setContent { RishaTheme { androidx.compose.runtime.CompositionLocalProvider(androidx.compose.ui.platform.LocalLayoutDirection provides androidx.compose.ui.unit.LayoutDirection.Rtl) { if (on) LiveStageScreen(st, ctl) { on = false } } } }
        repeat(30) { main.idleFor(java.time.Duration.ofMillis(60)); Thread.sleep(25) }
        val v = act.window.decorView; val b = Bitmap.createBitmap(v.width, v.height, Bitmap.Config.ARGB_8888); v.draw(Canvas(b)); save(b, name)
        assertNotEquals(was, st.view)
        on = false; repeat(4) { main.idleFor(java.time.Duration.ofMillis(60)) }
        assertEquals("العرض يرجع مثل ما جان", was, st.view); p.close()
    }
    @Test fun screenOpensLandscape() = screen("live_land.png", "w891dp-h411dp-land-xxhdpi")
    @Test fun screenOpensPortrait() = screen("live_port.png", "w411dp-h891dp-port-xxhdpi")
}
