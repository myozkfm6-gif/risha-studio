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
}
