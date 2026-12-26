package com.risha.studio

import com.risha.studio.engine.Project
import com.risha.studio.engine.cmd
import androidx.compose.ui.semantics.getOrNull
import com.risha.studio.workspace.*
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** أداة يصنعها المستخدم: تنسجل، تنحفظ بملف، تنقرا على جهاز ثاني، وتشتغل بمشروع ثاني بتراجع واحد. */
@RunWith(RobolectricTestRunner::class) @Config(sdk = [35])
class MacroShareTest : LabKit() {
    private fun strokes(p: Project) = p.summary.layers.sumOf { l -> l.cells.sumOf { it.strokes } }
    @Test fun recordShareAndPlay() {
        val p = drawn(); val st = WorkState(p); st.layerId = p.summary.layers.last().id; val n0 = strokes(p)
        st.startMacro(); st.run { p.exec(cmd("add_strokes", "layer" to st.layerId, "frame" to 0, "strokes" to org.json.JSONArray("""[{"id":0,"color":4278190080,"width":6,"brush":"pen","opacity":1,"points":[{"x":10,"y":10,"p":1},{"x":90,"y":90,"p":1}]}]"""))) }
        assertNull(st.message?.takeIf { "تعذر" in it }); assertEquals(n0 + 1, strokes(p))
        val m = st.stopMacro("خط مائل / تجربة")!!; assertEquals(1, m.steps.length())
        val f = MacroStore.file(ctx, m); assertTrue(f.name.endsWith(".rishatool") && f.length() > 50); val r = MacroStore.read(f.readBytes()); assertEquals(m.name, r.name)
        val p2 = drawn(); val s2 = WorkState(p2); s2.layerId = p2.summary.layers.first().id; val a = strokes(p2); val mine = p2.summary.layers.first().cells.sumOf { it.strokes }
        s2.playMacro(r); assertEquals("الرسالة ${s2.message}", a + 1, strokes(p2)); assertEquals("لازم على الطبقة المختارة", mine + 1, p2.summary.layers.first().cells.sumOf { it.strokes })
        s2.run { p2.undo() }; assertEquals(a, strokes(p2))
    }
    @Test fun badFilesAreRefused() {
        for (t in listOf("{}", "مو جيسن", """{"risha_tool":1,"tool":{"name":"x","layer":1,"frame":0,"steps":[]}}""", """{"risha_tool":1,"tool":{"name":"x","layer":1,"frame":0,"steps":[{"m":"../etc","a":{}}]}}"""))
            assertTrue(t, runCatching { MacroStore.read(t.toByteArray()) }.isFailure)
    }
}

/** أدراج العظام من الواجهة: ترتيب، زاوية، تصفير، إخفاء. */
@RunWith(RobolectricTestRunner::class) @org.robolectric.annotation.GraphicsMode(org.robolectric.annotation.GraphicsMode.Mode.NATIVE) @Config(sdk = [35], qualifiers = "w960dp-h465dp-land-xhdpi")
class DrawersTest : LabKit() {
    @Test fun drawersWork() {
        val p = fox(); val st = WorkState(p); val a = screen { MohoControlsDialog(st) {} }; spin(300)
        fun press(label: String) { val n = org.robolectric.shadows.ShadowDialog.getLatestDialog().window!!.decorView.let { d -> roots(d).flatMap { all(it.semanticsOwner.rootSemanticsNode) } }
            .firstOrNull { x -> x.config.getOrNull(androidx.compose.ui.semantics.SemanticsActions.OnClick) != null && all(x).any { t -> t.config.getOrNull(androidx.compose.ui.semantics.SemanticsProperties.Text).orEmpty().any { it.text == label } } && (label !in listOf("إخفاء", "إظهار", "تصفير") || all(x).size <= 2) }
            assertNotNull("ماكو «$label»", n); n!!.config[androidx.compose.ui.semantics.SemanticsActions.OnClick].action!!.invoke(); spin(300) }
        press("الأدراج"); press("رتّب كل العظام بأدراج"); assertTrue("${st.message}", "انرتبت" in st.message.orEmpty())
        fun state() = p.query("drawers_get", org.json.JSONObject("{\"frame\":0}")) as org.json.JSONObject
        val n = state().getJSONArray("sets").let { s -> (0 until s.length()).sumOf { i -> s.getJSONObject(i).getJSONArray("drawers").let { d -> (0 until d.length()).sumOf { d.getJSONObject(it).getJSONArray("bones").length() } } } }
        assertEquals(p.summary.bones.size, n)
        press("إخفاء"); val b = state().getJSONObject("bones"); assertTrue(b.keys().asSequence().any { b.getJSONObject(it).getBoolean("hidden") })
        press("إظهار"); press("تصفير"); val c = state().getJSONObject("bones"); assertTrue(c.keys().asSequence().any { c.getJSONObject(it).getBoolean("keyed") })
    }
}
