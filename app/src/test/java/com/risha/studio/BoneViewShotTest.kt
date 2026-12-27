package com.risha.studio

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import com.risha.studio.engine.Project
import com.risha.studio.workspace.BoneOverlay
import com.risha.studio.workspace.Mode
import com.risha.studio.workspace.WorkState
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** العظام الظاهرة: التحريك فقط افتراضياً، «كل العظام» يطلع الباقي، وتحكم العيون ينرسم عينين. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35])
class BoneViewShotTest {
    @Test fun controlBonesAndEyes() {
        val ctx = RuntimeEnvironment.getApplication()
        val (p, _) = Project.openBytes(ctx.assets.open("examples/set_moho_tony.risha").readBytes(), null)
        val st = WorkState(p); st.mode = Mode.Animate
        fun count() = st.cachedBones(0)[0].toInt()
        val few = count(); st.allBones = true; val all = count(); st.allBones = false
        println("BONES control=$few all=$all")
        assertTrue(few in 3 until all)
        assertEquals(few, count())
        p.call("look_at", org.json.JSONObject().put("from", 0)); st.touch()
        assertEquals(few + 1, count()); assertEquals(1, st.eyeBones.size)

        val s = p.summary; val w = s.width; val h = s.height
        val out = Bitmap.createBitmap(w * 2, h, Bitmap.Config.ARGB_8888); val c = Canvas(out)
        val fill = Paint(Paint.ANTI_ALIAS_FLAG); val line = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }; val label = Paint(Paint.ANTI_ALIAS_FLAG)
        for ((i, everything) in listOf(false, true).withIndex()) {
            c.save(); c.translate(i * w.toFloat(), 0f); c.clipRect(0, 0, w, h); c.drawColor(-1)
            com.risha.studio.engine.Renderer().draw(c, p.drawList(0f), p::bitmap)
            st.allBones = everything
            BoneOverlay.draw(c, st.cachedBones(0), null, 1f, emptyMap(), fill, line, label, st.eyeBones)
            c.restore()
        }
        System.getenv("SHOT_DIR")?.let { java.io.File(it, "n3_bones.png").outputStream().use { o -> out.compress(Bitmap.CompressFormat.PNG, 90, o) } }
    }

    /** «ارسم مسار»: خط واحد والشخصية كلها تمشي عليه، وطبقة الخط تنخفي. */
    @Test fun drawnPathMovesWholeCharacter() {
        val ctx = RuntimeEnvironment.getApplication()
        val (p, _) = Project.openBytes(ctx.assets.open("examples/set_moho_tony.risha").readBytes(), null)
        val st = WorkState(p); st.frame = 0
        val before = p.drawList(0f).size
        st.startPathDraw(); assertNotNull(st.pathDraw)
        val path = st.pathDraw!!.first
        val h = p.summary.height.toDouble()
        fun pt(x: Double) = org.json.JSONObject().put("x", x).put("y", h * 0.9).put("p", 1.0)
        val s = org.json.JSONObject().put("id", 0).put("color", 0xFF000000L).put("width", 4.0).put("brush", "pen").put("opacity", 1.0)
            .put("points", org.json.JSONArray(listOf(pt(100.0), pt(600.0), pt(1100.0))))
        p.exec(com.risha.studio.engine.cmd("add_strokes", "layer" to path, "frame" to 0, "strokes" to org.json.JSONArray(listOf(s))))
        st.finishPathDraw()
        println("PATH ${st.message}")
        assertNull(st.pathDraw); assertFalse(p.summary.layers.first { it.id == path }.visible)
        assertTrue(before > 0)
        val w = p.summary.width; val hh = p.summary.height; val out = Bitmap.createBitmap(w * 3, hh, Bitmap.Config.ARGB_8888); val c = Canvas(out)
        val last = (p.summary.frames - 1).toFloat()
        for ((i, f) in listOf(0f, last / 2, last).withIndex()) { c.save(); c.translate(i * w.toFloat(), 0f); c.clipRect(0, 0, w, hh); c.drawColor(-1); com.risha.studio.engine.Renderer().draw(c, p.drawList(f), p::bitmap); c.restore() }
        System.getenv("SHOT_DIR")?.let { java.io.File(it, "n3_path.png").outputStream().use { o -> out.compress(Bitmap.CompressFormat.PNG, 90, o) } }
    }

    /** ألوان الأعضاء + قالب إيد على طرف ساعد. */
    @Test fun limbColoursAndHandTemplate() {
        val ctx = RuntimeEnvironment.getApplication()
        val (p, _) = Project.openBytes(ctx.assets.open("examples/set_moho_tony.risha").readBytes(), null)
        val st = WorkState(p); st.mode = Mode.Animate
        fun colours(b: FloatArray) = (0 until b[0].toInt()).map { (b[1 + it * 8 + 5].toInt() shl 16) or (b[1 + it * 8 + 6].toInt() and 0xFFFF) }.toSet()
        st.limbColors = true; st.touch()
        val got = colours(st.cachedBones(0)); println("LIMBS ${got.size} ${got.map { Integer.toHexString(it) }}")
        assertTrue(got.size >= 4)
        val roles = p.query("bone_roles", org.json.JSONObject()) as org.json.JSONArray
        val at = (0 until roles.length()).first { roles.getJSONObject(it).getString("role").startsWith("forearm") }
        val fore = p.summary.bones[at].id
        val n = p.summary.bones.size
        val made = p.call("limb_template", org.json.JSONObject().put("bone", fore).put("kind", "hand")) as org.json.JSONArray
        assertEquals(11, made.length()); assertEquals(n + 11, p.summary.bones.size)
        st.mode = Mode.Rig; st.allBones = true; st.touch()
        val s = p.summary; val out = Bitmap.createBitmap(s.width, s.height, Bitmap.Config.ARGB_8888); val c = Canvas(out); c.drawColor(-1)
        val fill = Paint(Paint.ANTI_ALIAS_FLAG); val line = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }; val label = Paint(Paint.ANTI_ALIAS_FLAG)
        com.risha.studio.engine.Renderer().draw(c, p.drawList(0f), p::bitmap)
        BoneOverlay.draw(c, st.cachedBones(0), null, 1f, emptyMap(), fill, line, label)
        System.getenv("SHOT_DIR")?.let { java.io.File(it, "n4_limbs.png").outputStream().use { o -> out.compress(Bitmap.CompressFormat.PNG, 90, o) } }
        p.undo(); assertEquals(n, p.summary.bones.size)
    }

    /** مشي على مسار ثم قفل القدمين، على ملف موهو حقيقي. */
    @Test fun lockFeetOnARealWalk() {
        val ctx = RuntimeEnvironment.getApplication()
        val (p, _) = Project.openBytes(ctx.assets.open("examples/set_moho_tony.risha").readBytes(), null)
        val st = WorkState(p); st.frame = 0
        st.startPathDraw(); val path = st.pathDraw!!.first; val h = p.summary.height.toDouble()
        fun pt(x: Double) = org.json.JSONObject().put("x", x).put("y", h * 0.9).put("p", 1.0)
        val s = org.json.JSONObject().put("id", 0).put("color", 0xFF000000L).put("width", 4.0).put("brush", "pen").put("opacity", 1.0)
            .put("points", org.json.JSONArray(listOf(pt(500.0), pt(700.0), pt(900.0))))
        p.exec(com.risha.studio.engine.cmd("add_strokes", "layer" to path, "frame" to 0, "strokes" to org.json.JSONArray(listOf(s))))
        st.finishPathDraw()
        fun shot(name: String) {
            val w = p.summary.width; val hh = p.summary.height; val n = p.summary.frames
            val out = Bitmap.createBitmap(w * 4, hh, Bitmap.Config.ARGB_8888); val c = Canvas(out)
            for ((i, f) in listOf(n / 8, n / 4, n / 2, 3 * n / 4).withIndex()) { c.save(); c.translate(i * w.toFloat(), 0f); c.clipRect(0, 0, w, hh); c.drawColor(-1); com.risha.studio.engine.Renderer().draw(c, p.drawList(f.toFloat()), p::bitmap); c.restore() }
            System.getenv("SHOT_DIR")?.let { java.io.File(it, name).outputStream().use { o -> Bitmap.createScaledBitmap(out, w * 2, hh / 2, true).compress(Bitmap.CompressFormat.PNG, 90, o) } }
        }
        shot("n5_free.png")
        val r = p.call("lock_feet", org.json.JSONObject()) as org.json.JSONObject
        println("LOCK $r")
        assertTrue(r.getDouble("after") < r.getDouble("before"))
        shot("n5_lock.png")
        val added = (p.call("limb_weight", org.json.JSONObject()) as org.json.JSONObject).getInt("added")
        println("WEIGHT $added"); assertTrue(added >= 2)
    }
}
