package com.risha.studio

import android.graphics.Bitmap
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import com.risha.studio.engine.Native
import com.risha.studio.engine.Project
import com.risha.studio.home.ProjectStore
import com.risha.studio.livedraw.*
import com.risha.studio.ui.RishaTheme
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
import java.io.ByteArrayOutputStream
import java.io.File

/** الرسم الحي بالتطبيق: من الصورة لحد مشروع محفوظ بعظامه، بالمحرك الحقيقي. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w891dp-h411dp-land-xxhdpi")
class LiveDrawTests {
    private val ctx get() = RuntimeEnvironment.getApplication()
    private val shots = System.getProperty("shot.dir")?.let { File(it).apply { mkdirs() } }
    private val main get() = Shadows.shadowOf(android.os.Looper.getMainLooper())
    private val boy = listOf("../native", "native").map { File(it, "core/tests/data/live_boy.jpg") }.first { it.isFile }
    @Before fun up() { Native.load() }
    private fun until(what: String, ok: () -> Boolean) { val t = System.currentTimeMillis(); while (!ok()) { main.idleFor(java.time.Duration.ofMillis(20)); Thread.sleep(8); assertTrue(what, System.currentTimeMillis() - t < 60_000) } }
    private fun ready(size: Int = 1000): LiveDrawing { val l = LiveDrawing(ctx); l.opt = LiveOpt(size = size); l.load("ولد.jpg") { boy.readBytes() }; until("الصورة") { l.source != null }; return l }
    private fun done(size: Int = 1000) = ready(size).also { it.analyse(); until("التحليل") { !it.busy }; assertNull(it.problem, it.problem) }
    private fun LiveDrawing.of(part: String) = layers.first { it.part == part }

    @Test fun pictureToSavedRiggedProject() {
        val l = ready(); val seen = HashSet<Int>(); var early = false
        l.analyse(); until("التحليل") { seen.add(l.stage); if (l.busy && l.draftOnly) early = true; !l.busy }
        assertNull(l.problem); assertTrue("نتيجة أولية قبل الكاملة", early); assertTrue("المراحل $seen", seen.size >= 4)
        val s = l.report!!.getJSONObject("score"); assertTrue("$s", s.getDouble("color") > 0.85 && s.getDouble("shape") > 0.97)
        for (k in listOf("head", "hair", "nose", "mouth", "eye_l", "pupil_r", "neck", "torso", "arm_upper_l", "hand_r", "leg_l", "foot_r")) l.of(k)
        assertFalse("المرجع مخفي", l.of("reference").visible)
        assertEquals(l.original!!.width, l.result!!.width)
        // تعديل: نوع، اسم، ترتيب، إخفاء، دمج، وتراجع
        val id = l.of("hand_l").id; l.retype(id, "foot_l"); assertEquals("foot_l", l.layers.first { it.id == id }.part); l.undo(); assertEquals("hand_l", l.layers.first { it.id == id }.part)
        val hair = l.of("hair"); val at = l.layers.indexOf(hair); l.move(hair.id, 1); assertEquals(at + 1, l.layers.indexOfFirst { it.id == hair.id }); l.undo()
        l.rename(hair.id, "شعر بني"); l.visible(l.of("nose")); assertFalse(l.of("nose").visible); l.undo()
        val n = l.drawn.size; l.merge(l.of("pupil_l").id); assertEquals(n - 1, l.drawn.size); l.undo(); assertEquals(n, l.drawn.size)
        l.select(hair.id); until("الجزء ينعرض") { l.focus != null }
        // المفاصل: تصحيح وبعدها عظام
        val hip = l.joints.first { it.name == "hip" }; l.moveJoint("hip", hip.x, hip.y + 4); l.removeJoint("hand_l"); assertFalse(l.joints.any { it.name == "hand_l" })
        l.buildRig(); assertNull(l.detail, l.problem); assertTrue("${l.rig}", l.rig!!.getInt("bones") >= 12)
        // تسليم بالإنكليزي: أسماء الطبقات تتبع اللغة، والي سماه المستخدم يبقى
        val t = LiveText.load(ctx).with("en"); val p = l.hand(t)!!; val dir = kotlin.io.path.createTempDirectory("ld").toFile(); p.file = File(dir, "boy.risha"); p.save(); p.close()
        val (q, warn) = Project.open(File(dir, "boy.risha")); assertEquals("", warn)
        assertEquals("شعر بني", q.summary.layers.first { it.part == "hair" }.name); assertEquals("Upper arm · left", q.summary.layers.first { it.part == "arm_upper_l" }.name)
        assertTrue(q.summary.bones.any { it.name == "عضد يسار" }); val rest = q.drawList(0f)
        q.call("apply_preset", com.risha.studio.engine.obj("name" to "walk", "from" to 0, "to" to 47)); assertFalse("تتحرك", rest.contentEquals(q.drawList(12f)))
        q.close(); l.dispose(); dir.deleteRecursively()
    }

    @Test fun storeKeepsTheResult() {
        val l = done(700); val store = ProjectStore(ctx); val p = store.adopt(l.hand(LiveText.load(ctx))!!, "ولد"); assertTrue(p.file!!.isFile); assertTrue(store.list().any { it.file == p.file }); p.close(); l.dispose()
    }

    @Test fun pauseCancelAndBadPictures() {
        val l = ready(2000); l.analyse(); l.pause(true); until("بدت") { l.busy }; repeat(20) { main.idleFor(java.time.Duration.ofMillis(20)); Thread.sleep(20) }; val a = Native.nLiveProgress(); Thread.sleep(200); assertEquals("واگفة", a, Native.nLiveProgress()); assertTrue(l.busy)
        l.pause(false); l.cancel(); until("انلغت") { !l.busy }; assertEquals("cancelled", l.problem)
        l.analyse(); until("ترجع تشتغل") { !l.busy }; assertNull(l.problem)
        l.load("x.png") { "not an image".toByteArray() }; until("رفض") { !l.busy }; assertEquals("e_read", l.problem); assertNotNull("النتيجة القديمة تبقى", l.project)
        l.dispose()
        // إغلاق بنص الشغل: ما يطيح والجاي يشتغل
        val m = ready(1500); m.analyse(); main.idle(); m.dispose(); val k = done(600); assertNotNull(k.project); k.dispose()
    }

    @Test fun otherFormatsAndSettings() {
        val b = Bitmap.createBitmap(80, 60, Bitmap.Config.ARGB_8888); b.eraseColor(-0x10000)
        val png = ByteArrayOutputStream().also { b.compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray(); assertSame("تمر بدون تغيير", png, LiveDrawing.prepare("a.png", png).bytes)
        val o = LiveOpt(1300, 5.5f, 0.3f, 22f, 0.8f, false); assertEquals(o, LiveOpt.of(o.json())); assertEquals(LiveOpt(), LiveOpt.of(null))
        val l = done(700); l.dispose(); assertEquals("آخر إعدادات ناجحة ترجع", 700, LiveDrawing(ctx).opt.size)
        val g = Bitmap.createBitmap(40, 30, Bitmap.Config.ARGB_8888); g.eraseColor(-1); val h = g.copy(Bitmap.Config.ARGB_8888, true); h.setPixel(5, 5, -0x1000000); val d = LiveDrawing.difference(g, h); assertNotEquals(d.getPixel(5, 5), d.getPixel(9, 9)); assertEquals(245, d.getPixel(9, 9) and 255)
    }

    @Test fun fourteenLanguagesCoverEverything() {
        val t = LiveText.load(ctx); assertEquals(14, LiveText.LANGS.size); assertEquals("ar", t.lang)
        val ui = File("src/main/java/com/risha/studio/livedraw/LiveDrawScreen.kt").readText(); val keys = Regex("t\\[\"(\\w+)\"]").findAll(ui).map { it.groupValues[1] }.toMutableSet().apply { STAGES.forEach { add("s_$it") }; LiveView.entries.forEach { add(it.key) }; LiveTab.entries.forEach { add(it.key) }; addAll(listOf("m_color", "m_edges", "m_shape", "size", "color", "lines", "speck", "smooth", "e_read", "e_small", "e_big", "e_fail", "cancelled", "need", "pause", "resume")) }
        for (lang in LiveText.LANGS) { val x = t.with(lang); for (k in keys) assertNotEquals("$lang $k", k, x[k]); for (j in JOINTS) assertNotEquals(j, x.joint(j))
            for (p in listOf("head", "hair_lock_3", "arm_lower_l_2", "detail_7", "button_1", "face_lines", "placket", "collar_r", "reference", "background", "dots", "cheek")) assertNotEquals("$lang $p", p, x.part(p)) }
        assertEquals("الساعد · يسار 2", t.part("arm_lower_l_2")); assertTrue(t.rtl && t.with("fa").rtl && !t.with("ja").rtl)
        // المحرك ما بيه لغة: نفس المفاتيح بأي لغة شاشة
        LiveText.save(ctx, "ja"); assertEquals("ja", LiveText.load(ctx).lang); val l = done(600); l.of("head"); l.dispose(); LiveText.save(ctx, "ar")
    }

    private fun shot(name: String, l: LiveDrawing, tab: LiveTab, view: LiveView, q: String) {
        RuntimeEnvironment.setQualifiers(q); val act = Robolectric.buildActivity(ComponentActivity::class.java).setup().get()
        act.setContent { RishaTheme { LiveDrawPanel(l, false, {}, {}, {}, tab0 = tab, view0 = view) } }; repeat(6) { main.idleFor(java.time.Duration.ofMillis(60)); Thread.sleep(20) }
        val v = act.window.decorView; val b = Bitmap.createBitmap(v.width, v.height, Bitmap.Config.ARGB_8888); v.draw(android.graphics.Canvas(b)); shots?.let { d -> File(d, name).outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 100, it) } }
        val px = IntArray(b.width * b.height); b.getPixels(px, 0, b.width, 0, 0, b.width, b.height); assertTrue("الشاشة مرسومة", px.toHashSet().size > 60); act.finish()
    }
    @Test fun screens() {
        val land = "w891dp-h411dp-land-xhdpi"; val port = "w411dp-h891dp-port-xhdpi"
        val e = LiveDrawing(ctx); shot("40_live_empty.png", e, LiveTab.Compare, LiveView.Result, port)
        val l = done(); shot("41_live_compare.png", l, LiveTab.Compare, LiveView.Result, land); shot("42_live_diff.png", l, LiveTab.Compare, LiveView.Diff, port)
        l.select(l.of("torso").id); until("الجزء") { l.focus != null }; shot("43_live_parts.png", l, LiveTab.Parts, LiveView.Result, land); l.removeJoint("wrist_l"); l.buildRig(); until("رسم") { l.result != null }
        shot("44_live_joints.png", l, LiveTab.Joints, LiveView.Result, port); LiveText.save(ctx, "ja"); shot("45_live_ja.png", l, LiveTab.Settings, LiveView.Overlay, land); LiveText.save(ctx, "ar"); l.dispose(); e.dispose()
    }
}
