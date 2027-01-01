package com.risha.studio

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.getOrNull
import com.risha.studio.export.ApngWriter
import com.risha.studio.export.Exporter
import com.risha.studio.export.Format
import com.risha.studio.film.Animatic
import com.risha.studio.film.Film
import com.risha.studio.film.Srt
import com.risha.studio.workspace.*
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** شاشة «ميزات إضافية»: كل تبويب ينفتح وأزراره تنضغط بدون خطأ محرك، والصيغ الجديدة ملفاتها صحيحة. */
@RunWith(RobolectricTestRunner::class) @GraphicsMode(GraphicsMode.Mode.NATIVE) @Config(sdk = [35], qualifiers = "w600dp-h3000dp-xhdpi")
class MoreFeaturesTest : LabKit() {
    @Test fun tabs() {
        val bad = ArrayList<String>(); var total = 0
        for (tab in 0..5) {
            val p = if (tab == 2) fox() else drawn()
            val st = WorkState(p); st.layerId = p.summary.layers.last().id; st.moreTab = tab
            if (tab == 2) st.selBone = p.summary.bones[2].id
            val a = screen { MoreFeaturesDialog(st) {} }; spin(400)
            // أزرار تفتح منتقي ملفات أو تسد الشاشة نتركها
            val skip = listOf("استورد ملف ABR", "اختار فيديو", "افتح صورة", "ضيف صوت", "عاين", "أنيماتيك", "رسم", "إطارات", "عظام", "مؤثرات", "إنتاج", "تنظيم")
            val done = HashSet<String>()
            while (done.size < 60) {
                val next = dialogButtons().firstOrNull { (t, _) -> t !in done && skip.none { t.startsWith(it) } } ?: break
                done += next.first; st.message = null
                next.second.config[SemanticsActions.OnClick].action!!.invoke(); spin(60)
                val m = st.message.orEmpty()
                println("MORE $tab | ${next.first} | $m")
                if (Regex("[a-z]{5,}|Exception|غير معروف").containsMatchIn(m)) bad += "$tab ${next.first}: $m"
                // القوائم المنسدلة تنسد
                if (next.first.endsWith("▾")) dialogButtons().lastOrNull()?.second?.config?.get(SemanticsActions.OnClick)?.action?.invoke()
            }
            println("MORE tab $tab pressed ${done.size}"); total += done.size
            assertTrue(p.drawList(0f).size > 20)
            org.robolectric.shadows.ShadowDialog.getLatestDialog()?.dismiss()
        }
        assertEquals(emptyList<String>(), bad); assertTrue("$total", total > 30)
    }

    private fun dialogButtons() = listOfNotNull(org.robolectric.shadows.ShadowDialog.getLatestDialog()).filter { it.isShowing }.flatMap { d ->
        roots(d.window!!.decorView).flatMap { all(it.semanticsOwner.rootSemanticsNode) }
    }.filter { it.config.getOrNull(SemanticsActions.OnClick) != null && !it.config.contains(androidx.compose.ui.semantics.SemanticsProperties.Disabled) }
        .map { n -> all(n).flatMap { it.config.getOrNull(androidx.compose.ui.semantics.SemanticsProperties.Text).orEmpty() }.joinToString(" ") { it.text } to n }.filter { it.first.isNotBlank() }

    @Test fun apngAndGltf() {
        val p = drawn()
        val (f, _) = Exporter.exportTo(ctx, p, Format.Apng, 0, 0.25f, true, null, false, null) {}
        val b = f.readBytes(); val s = String(b, Charsets.ISO_8859_1)
        assertEquals("PNG", s.substring(1, 4))
        assertEquals(p.summary.frames, Regex("fcTL").findAll(s).count())
        assertTrue(s.indexOf("acTL") in 0 until s.indexOf("IDAT")); assertTrue(s.endsWith("IEND\u00ae\u0042\u0060\u0082"))
        // أول إطار ينقرا كصورة عادية
        assertNotNull(android.graphics.BitmapFactory.decodeByteArray(b, 0, b.size))
        val (g, _) = Exporter.exportTo(ctx, p, Format.Gltf, 0, 1f, false, null, false, null) {}
        assertEquals("glTF", String(g.readBytes().copyOf(4)))
        p.close()
    }

    @Test fun srtAndAnimatic() {
        val lines = Srt.parse("\uFEFF1\r\n00:00:01,000 --> 00:00:02,500\r\nهلو\r\nشلونك\r\n\r\n2\n00:01:00.100 --> 00:01:02.000\n<i>تمام</i>\n")
        assertEquals(2, lines.size); assertEquals("هلو\nشلونك", lines[0].text); assertEquals("تمام", lines[1].text); assertEquals(60.1, lines[1].from, 1e-9)
        val film = Srt.addTo(Film("f", 1280, 720, 24), lines)
        assertEquals(lines.map { it.text }, Srt.parse(Srt.write(Srt.of(film))).map { it.text })
        val a = Animatic.film("a", "x.risha", 800, 600, 24, 48, listOf(JSONObject().put("frame", 5).put("seconds", 2).put("action", "يمشي"), JSONObject().put("frame", 20).put("seconds", 1)))
        assertEquals(72, a.len); assertEquals(1, a.tracks[1].clips.size)
    }
}
