package com.risha.studio

import com.risha.studio.engine.Project
import com.risha.studio.engine.cmd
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
