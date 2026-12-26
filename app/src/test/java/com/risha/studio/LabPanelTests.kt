package com.risha.studio

import androidx.compose.ui.node.RootForTest
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import android.view.View
import android.view.ViewGroup
import com.risha.studio.engine.Project
import com.risha.studio.engine.cmd
import com.risha.studio.engine.obj
import com.risha.studio.home.Examples
import com.risha.studio.home.ProjectStore
import com.risha.studio.workspace.*
import org.json.JSONArray
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** كل زر بلوحة «ميزات ريشة» ينضغط فعلياً: لازم المشروع يتغير أو تطلع رسالة مفهومة، بدون ولا خطأ محرك. */
abstract class LabKit : UiKit() {
    fun roots(v: View): List<RootForTest> = (if (v is RootForTest) listOf(v) else emptyList()) + if (v is ViewGroup) (0 until v.childCount).flatMap { roots(v.getChildAt(it)) } else emptyList()
    fun all(n: SemanticsNode): List<SemanticsNode> = listOf(n) + n.children.flatMap { all(it) }
    private fun words(n: SemanticsNode): String = all(n).flatMap { it.config.getOrNull(SemanticsProperties.Text).orEmpty() }.joinToString(" ") { it.text }
    fun buttons(a: android.app.Activity) = roots(a.window.decorView).flatMap { all(it.semanticsOwner.rootSemanticsNode) }
        .filter { it.config.getOrNull(SemanticsActions.OnClick) != null && it.config.getOrNull(SemanticsProperties.Disabled) == null }.map { words(it) to it }.filter { it.first.isNotBlank() }

    /** رسم بخطوط وتعبئات وعظام، حتى كل الأدوات تلگي شي تشتغل عليه. */
    fun drawn(): Project {
        val p = Project.create("مختبر", 800, 600, 24, 48, null)
        fun ring(x: Double, y: Double, r: Double, c: Long) = obj("id" to 0, "color" to 0xFF1B2430, "width" to 6.0, "brush" to "pen", "opacity" to 1.0, "closed" to true, "fill" to c,
            "points" to JSONArray((0 until 24).map { val t = it * Math.PI / 12; obj("x" to x + r * Math.cos(t), "y" to y + r * Math.sin(t), "p" to 1.0) }))
        val first = p.summary.layers.first().id
        val ids = listOf(first) + (1..3).map { (p.exec(cmd("add_layer", "name" to "شكل $it")) as org.json.JSONObject).getLong("id") }
        ids.forEachIndexed { i, l -> p.exec(cmd("add_strokes", "layer" to l, "frame" to 0, "strokes" to JSONArray(listOf(ring(200.0 + 130 * i, 200.0 + 40 * (i % 2), 60.0, listOf(0xFFFF8A1EL, 0xFF2EA8E6L, 0xFF2EB872L, 0xFFF43D4EL)[i]))))) }
        return p
    }
    fun fox(): Project { val e = Examples.items.first { it.file == "fox.risha" }; return ProjectStore(ctx).import(Examples.bytes(ctx, e), "مختبر ثعلب ${System.nanoTime()}").first }

    private val heads = listOf("الخطوط والألوان", "ظل تلقائي", "الأنماط الموحدة", "ثني وسحب بدون", "لفّة راس مجسمة", "العظام سحب", "سائل يلتحم", "قدام وورا", "مجسم ثلاثي", "فيزياء الأجسام", "ذراع ألعاب")
    fun press(section: String, title: String, make: () -> Project, skip: List<String> = emptyList(), before: (WorkState) -> Unit = {}): List<String> {
        val names = ArrayList<String>(); val log = ArrayList<String>(); val bad = ArrayList<String>(); var i = 0
        val p = make(); val st = WorkState(p); st.layerId = p.summary.layers.last().id; before(st)
        val a = screen { LabPanelContent(st, section) }; spin(300)
        while (true) {
            val list = buttons(a).filter { (t, _) -> heads.none { t.startsWith(it) } && t !in skip }.map { it.first }; if (names.isEmpty()) names += list
            if (i >= list.size || i > 60) break
            val label = list[i++]; val n = buttons(a).firstOrNull { it.first == label }?.second ?: continue
            st.message = null; val was = st.tick; val lab = st.lab
            n.config[SemanticsActions.OnClick].action!!.invoke(); spin(80)
            log += "$section | $label | ${if (st.tick != was) "تغيّر" else "—"} | ${st.lab ?: ""} | ${st.message ?: ""}"
            if (st.message?.let { m -> bad(m) } == true) bad += log.last()
        }
        log.forEach { println("LAB $it") }; val img = p.renderBox(); assertTrue("ما انرسم بعد $section", img)
        assertEquals(emptyList<String>(), bad); assertTrue(log.isNotEmpty()); p.close(); return log
    }
    private fun bad(m: String) = Regex("[a-z]{4,}|غير موجود|غير معروف|ناقص|Exception").containsMatchIn(m)
    private fun Project.renderBox() = listOf(0f, 12f, 40f).all { drawList(it).size > 20 }
}

@RunWith(RobolectricTestRunner::class) @GraphicsMode(GraphicsMode.Mode.NATIVE) @Config(sdk = [35], qualifiers = "w411dp-h2400dp-xhdpi")
class LabLinesTest : LabKit() { @Test fun go() { press("line", "الخطوط والألوان", ::drawn); } }
@RunWith(RobolectricTestRunner::class) @GraphicsMode(GraphicsMode.Mode.NATIVE) @Config(sdk = [35], qualifiers = "w411dp-h2400dp-xhdpi")
class LabShadeTest : LabKit() { @Test fun go() { press("shade", "ظل تلقائي", ::drawn) } }
@RunWith(RobolectricTestRunner::class) @GraphicsMode(GraphicsMode.Mode.NATIVE) @Config(sdk = [35], qualifiers = "w411dp-h2400dp-xhdpi")
class LabStyleTest : LabKit() { @Test fun go() { press("style", "الأنماط الموحدة", ::drawn) } }
@RunWith(RobolectricTestRunner::class) @GraphicsMode(GraphicsMode.Mode.NATIVE) @Config(sdk = [35], qualifiers = "w411dp-h2400dp-xhdpi")
class LabBendTest : LabKit() { @Test fun go() { press("bend", "ثني وسحب بدون عظام", ::drawn) } }
@RunWith(RobolectricTestRunner::class) @GraphicsMode(GraphicsMode.Mode.NATIVE) @Config(sdk = [35], qualifiers = "w411dp-h2400dp-xhdpi")
class LabTurnTest : LabKit() { @Test fun go() { press("turn", "لفّة راس مجسمة", ::drawn) } }
@RunWith(RobolectricTestRunner::class) @GraphicsMode(GraphicsMode.Mode.NATIVE) @Config(sdk = [35], qualifiers = "w411dp-h2400dp-xhdpi")
class LabBoneTest : LabKit() { @Test fun go() { press("bone", "العظام", ::fox) { it.selBone = it.project.summary.bones[2].id } } }
@RunWith(RobolectricTestRunner::class) @GraphicsMode(GraphicsMode.Mode.NATIVE) @Config(sdk = [35], qualifiers = "w411dp-h2400dp-xhdpi")
class LabLiquidTest : LabKit() { @Test fun go() { press("liquid", "سائل يلتحم", ::drawn); } }
@RunWith(RobolectricTestRunner::class) @GraphicsMode(GraphicsMode.Mode.NATIVE) @Config(sdk = [35], qualifiers = "w411dp-h2400dp-xhdpi")
class LabDepthTest : LabKit() { @Test fun go() { press("depth", "قدام وورا تلقائي", ::drawn) } }
@RunWith(RobolectricTestRunner::class) @GraphicsMode(GraphicsMode.Mode.NATIVE) @Config(sdk = [35], qualifiers = "w411dp-h2400dp-xhdpi")
class LabBodyTest : LabKit() { @Test fun go() { press("body", "فيزياء الأجسام", ::drawn) } }
@RunWith(RobolectricTestRunner::class) @GraphicsMode(GraphicsMode.Mode.NATIVE) @Config(sdk = [35], qualifiers = "w411dp-h2400dp-xhdpi")
class LabSolidTest : LabKit() { @Test fun go() { press("obj", "مجسم ثلاثي الأبعاد", ::drawn, listOf("استورد OBJ (وملف الألوان MTL)")) { st ->
    val v = listOf("0 0 0", "1 0 0", "1 1 0", "0 1 0", "0 0 1", "1 0 1", "1 1 1", "0 1 1").joinToString("\n") { "v $it" }
    val r = st.project.call("import_obj", obj("obj" to v + "\nf 1 2 3 4\nf 5 6 7 8\nf 1 2 6 5\nf 2 3 7 6\nf 3 4 8 7\nf 4 1 5 8\n", "mtl" to "", "name" to "مكعب")) as org.json.JSONObject; st.layerId = r.getLong("layer") } } }

/** النتيجة نفسها: مو بس الزر ينضغط، الرسم لازم يتغير صح. */
@RunWith(RobolectricTestRunner::class) @GraphicsMode(GraphicsMode.Mode.NATIVE) @Config(sdk = [35], qualifiers = "w411dp-h891dp-xhdpi")
class LabResultsTest : LabKit() {
    private fun state(p: Project) = WorkState(p).also { it.layerId = p.summary.layers.last().id }
    private fun WorkState.mid(l: Long, f: Int): Pair<Float, Float> { val was = frame; frame = f; val b = layerBox(l)!!; frame = was; return (b[0] + b[2]) / 2 to (b[1] + b[3]) / 2 }
    private fun drag(st: WorkState, l: Lab, vararg p: Pair<Float, Float>) { val i = LabInput(st); assertTrue(i.down(l, p[0].first, p[0].second)); p.drop(1).forEach { i.move(l, it.first, it.second) }; i.up(l) }

    @Test fun ballFallsAndRests() {
        val p = drawn(); val st = state(p); val (a, b) = p.summary.layers.takeLast(2).map { it.id }; st.labBodies = mapOf(a to LabBody(round = true), b to LabBody(round = true)); st.labWalls = true
        val y0 = st.mid(a, 0).second; st.runBodies(); assertTrue(st.message!!, st.message!!.contains("2"))
        assertTrue("${st.mid(a, 6).second - y0}", st.mid(a, 6).second - y0 in 25f..60f) // ٠٫٢٥ ثانية: نص×١٤٠٠×٠٫٠٦٢٥ ≈ ٤٤
        assertTrue(st.mid(a, 47).second in 520f..545f); p.undo(); assertEquals(y0, st.mid(a, 47).second, 0.5f); p.close()
    }
    @Test fun throwPictures() {
        val p = fox(); val st = state(p); val l = p.summary.layers.first { it.name == "body" }.id; val (x, y) = st.mid(l, 0); st.labBodies = mapOf(l to LabBody())
        drag(st, Lab.Throw, x to y, x + 40 to y - 60, x + 90 to y - 140); assertTrue(st.message ?: "", st.message!!.contains("انحسبت")); assertTrue(st.mid(l, 5).first > x + 20); assertTrue(st.mid(l, 5).second < y - 20); p.close()
    }
    @Test fun contourThenPull() {
        val p = drawn(); val st = state(p); val (x, y) = st.mid(st.layerId, 0); val b0 = st.layerBox(st.layerId)!!
        drag(st, Lab.Contour, *(0..24).map { x + 75 * kotlin.math.cos(it * 0.2618f) to y + 75 * kotlin.math.sin(it * 0.2618f) }.toTypedArray()); st.lab = Lab.Warp
        val pts = st.labPoints()!!.pts; assertTrue("${pts.size}", pts.size >= 8); val right = pts.maxBy { it[0] }; drag(st, Lab.Warp, right[0] to right[1], right[0] + 20 to right[1], right[0] + 60 to right[1])
        val b1 = st.layerBox(st.layerId)!!; assertTrue("${b0[2]} ${b1[2]}", b1[2] > b0[2] + 8); assertEquals(b0[0], b1[0], 6f); p.close()
    }
    @Test fun curverBends() {
        val p = drawn(); val st = state(p); p.call("curver_add", obj("layer" to st.layerId, "n" to 4)); st.lab = Lab.Curver; val pts = st.labPoints()!!.pts; assertEquals(4, pts.size); val b0 = st.layerBox(st.layerId)!!
        drag(st, Lab.Curver, pts[3][0] to pts[3][1], pts[3][0] + 10 to pts[3][1] + 50); assertFalse(b0.contentEquals(st.layerBox(st.layerId)!!)); p.close()
    }
    @Test fun oneStyleRecoloursAll() {
        val p = drawn(); val s = p.call("style_set", obj("name" to "جلد", "fill" to 0xFF112233L)); val id = (p.query("styles", org.json.JSONObject()) as JSONArray).getJSONObject(0).getLong("id")
        p.summary.layers.forEach { p.call("style_apply", obj("layer" to it.id, "ids" to JSONArray(), "style" to id)) }
        fun at(x: Int, y: Int): Int { val b = com.risha.studio.engine.Renderer().renderFrame(p, 0f, 1f, true); return b.getPixel(x, y) }
        assertEquals(0xFF112233.toInt(), at(200, 200)); p.call("style_set", obj("id" to id, "fill" to 0xFF55AA66L)); assertEquals(0xFF55AA66.toInt(), at(200, 200)); assertEquals(0xFF55AA66.toInt(), at(460, 200)); assertNotNull(s.toString()); p.close()
    }
    @Test fun gamePackOpens() {
        val p = drawn(); val f = java.io.File(ctx.cacheDir, "g.zip"); val m = com.risha.studio.export.GamePack.write(p, "hero", f, 0.25f) {}; assertTrue(m, m.contains("48"))
        val z = java.util.zip.ZipFile(f); val j = org.json.JSONObject(z.getInputStream(z.getEntry("hero.json")).reader().readText()); assertEquals(48, j.getJSONObject("frames").length())
        val img = android.graphics.BitmapFactory.decodeStream(z.getInputStream(z.getEntry("hero.png"))); val q = j.getJSONObject("frames").getJSONObject("hero_0047.png").getJSONObject("frame"); assertTrue(q.getInt("x") + q.getInt("w") <= img.width && q.getInt("y") + q.getInt("h") <= img.height)
        assertEquals(0, img.getPixel(2, 2) ushr 24); assertEquals(255, img.getPixel(50, 50) ushr 24); val g = z.getInputStream(z.getEntry("hero.tres")).reader().readText(); assertEquals(48, Regex("AtlasTexture").findAll(g).count()); z.close(); p.close()
    }
    @Test fun gamepadMovesDial() {
        val p = drawn(); val st = state(p); st.mode = Mode.Animate; p.call("turn_add", obj("layers" to JSONArray(p.summary.layers.map { it.id }), "max" to 38, "bulge" to 0.75, "dial" to true)); val was = p.drawList(0f)
        val d = PadDriver(st); d.sticks(0.9f, 0f, 0f, 0f); assertFalse(was.contentEquals(p.drawList(0f))); assertTrue(d.button(android.view.KeyEvent.KEYCODE_BUTTON_X)); assertTrue(d.button(android.view.KeyEvent.KEYCODE_BUTTON_R1)); assertEquals(1, st.frame); assertFalse(d.button(9999))
        assertEquals(0f to 0f, com.risha.studio.engine.Pad.dead(0.08f, 0.05f)); assertEquals(1f, com.risha.studio.engine.Pad.dead(1f, 0f).first, 1e-3f); p.close()
    }
}

/** مسطرة اللون لازم تتحرك من أي مكان، حتى إذا كانت على آخرها. */
@RunWith(RobolectricTestRunner::class) @GraphicsMode(GraphicsMode.Mode.NATIVE) @Config(sdk = [35], qualifiers = "w960dp-h465dp-land-xhdpi")
class ColourSliderTest : LabKit() {
    @Test fun slidersMoveFromTheEnds() {
        val p = drawn(); val a = screen { com.risha.studio.workspace.WorkspaceScreen(p, com.risha.studio.home.ProjectStore(ctx)) {} }; spin(600)
        val st = com.risha.studio.workspace.PadDriver::class.java.getDeclaredField("st").apply { isAccessible = true }.get(com.risha.studio.engine.Pad.user) as com.risha.studio.workspace.WorkState
        st.color = 0xFFFFF6EA.toInt(); st.touch(); roots(a.window.decorView).flatMap { all(it.semanticsOwner.rootSemanticsNode) }.first { "اللون الحالي" in it.config.getOrElseNullable(androidx.compose.ui.semantics.SemanticsProperties.ContentDescription) { null }.orEmpty() }.config[androidx.compose.ui.semantics.SemanticsActions.OnClick].action!!.invoke(); spin(500); snap(a, "sl.png")
        fun sl() = roots(a.window.decorView).flatMap { all(it.semanticsOwner.rootSemanticsNode) }.filter { it.config.getOrElseNullable(androidx.compose.ui.semantics.SemanticsActions.SetProgress) { null } != null && it.boundsInWindow.left > 360 && it.boundsInWindow.width > 1 }.sortedBy { it.boundsInWindow.top }
        val b = sl()[2].boundsInWindow; val t0 = android.os.SystemClock.uptimeMillis()
        fun ev(k: Int, x: Float) { val m = android.view.MotionEvent.obtain(t0, android.os.SystemClock.uptimeMillis(), k, x, b.center.y, 0); a.window.decorView.dispatchTouchEvent(m); m.recycle(); spin(40) }
        println("LAB حدود $b"); ev(0, b.left + 24f); println("LAB بعد اللمس ${"%06X".format(st.color)}")
        for (i in 1..10) { ev(2, b.left + 24f + i * b.width * 0.07f); println("LAB $i ${"%06X".format(st.color)}") }; ev(1, b.left + b.width * 0.7f)
        val hsv = FloatArray(3).also { android.graphics.Color.colorToHSV(st.color, it) }; org.junit.Assert.assertTrue("السطوع بقى ${hsv[2]}", hsv[2] < 0.5f)
    }
}
