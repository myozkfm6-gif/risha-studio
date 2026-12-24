package com.risha.studio.workspace

import com.risha.studio.ui.AlertDialog
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.*
import com.risha.studio.ui.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.risha.studio.engine.cmd
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

/** مرجع ثلاثي الأبعاد (مثل مجسّم ibisPaint/Clip Studio): شكل سلكي تلفّه وترسم فوكه. للعرض بس إلا إذا طبعته بطبقة. */
data class Ref3D(val kind: Int = 4, val yaw: Float = 25f, val pitch: Float = -10f, val size: Float = 0.45f, val cx: Float = 0.5f, val cy: Float = 0.5f) {
    companion object {
        val KINDS = listOf("مكعب", "كرة", "أسطوانة", "راس", "مانيكان")
        private fun box(o: MutableList<FloatArray>, x: Float, y: Float, z: Float, sx: Float, sy: Float, sz: Float) {
            val c = listOf(-1f, 1f)
            val v = c.flatMap { a -> c.flatMap { b -> c.map { d -> floatArrayOf(x + a * sx, y + b * sy, z + d * sz) } } }
            for (i in v.indices) for (j in i + 1 until v.size) {
                val diff = (0..2).count { v[i][it] != v[j][it] }
                if (diff == 1) o += floatArrayOf(v[i][0], v[i][1], v[i][2], v[j][0], v[j][1], v[j][2])
            }
        }
        private fun ring(o: MutableList<FloatArray>, n: Int, f: (Double) -> FloatArray) {
            for (i in 0 until n) { val a = f(2 * PI * i / n); val b = f(2 * PI * (i + 1) / n); o += floatArrayOf(a[0], a[1], a[2], b[0], b[1], b[2]) }
        }
        private fun sphere(o: MutableList<FloatArray>, x: Float, y: Float, z: Float, r: Float, lat: Int = 5, lon: Int = 8) {
            for (k in 1 until lat) { val p = PI * k / lat - PI / 2; val rr = (r * cos(p)).toFloat(); val yy = (y + r * sin(p)).toFloat()
                ring(o, 32) { t -> floatArrayOf(x + rr * cos(t).toFloat(), yy, z + rr * sin(t).toFloat()) } }
            for (k in 0 until lon) { val t = PI * k / lon
                ring(o, 32) { p -> floatArrayOf(x + (r * cos(p) * cos(t)).toFloat(), y + (r * sin(p)).toFloat(), z + (r * cos(p) * sin(t)).toFloat()) } }
        }
        /** قطع ثلاثية الأبعاد بوحدة -1..1 تقريباً (y لفوك). */
        fun model(kind: Int): List<FloatArray> {
            val o = ArrayList<FloatArray>()
            when (kind) {
                0 -> box(o, 0f, 0f, 0f, 0.7f, 0.7f, 0.7f)
                1 -> sphere(o, 0f, 0f, 0f, 0.9f)
                2 -> { listOf(-0.9f, 0.9f).forEach { y -> ring(o, 32) { t -> floatArrayOf(0.6f * cos(t).toFloat(), y, 0.6f * sin(t).toFloat()) } }
                    for (k in 0 until 8) { val t = PI * 2 * k / 8; val x = 0.6f * cos(t).toFloat(); val z = 0.6f * sin(t).toFloat(); o += floatArrayOf(x, -0.9f, z, x, 0.9f, z) } }
                3 -> { // راس: كرة الجمجمة + خط الوسط + خط العيون + الفك (طريقة لوميس)
                    sphere(o, 0f, 0.15f, 0f, 0.75f, 4, 4)
                    ring(o, 32) { t -> floatArrayOf(0f, 0.15f + 0.75f * sin(t).toFloat(), 0.75f * cos(t).toFloat()) }
                    ring(o, 32) { t -> floatArrayOf(0.75f * cos(t).toFloat(), 0.15f, 0.75f * sin(t).toFloat()) }
                    val jaw = listOf(floatArrayOf(-0.55f, -0.2f, 0.35f), floatArrayOf(-0.35f, -0.75f, 0.45f), floatArrayOf(0f, -0.95f, 0.6f), floatArrayOf(0.35f, -0.75f, 0.45f), floatArrayOf(0.55f, -0.2f, 0.35f))
                    for (i in 0 until jaw.size - 1) o += jaw[i] + jaw[i + 1]
                    o += floatArrayOf(0f, 0.15f, 0.75f, 0f, -0.95f, 0.6f)
                }
                else -> { // مانيكان: صناديق للجسم والأطراف وكرة للراس
                    sphere(o, 0f, 0.78f, 0f, 0.13f, 3, 4)
                    box(o, 0f, 0.62f, 0f, 0.04f, 0.04f, 0.04f)
                    box(o, 0f, 0.4f, 0f, 0.2f, 0.18f, 0.1f)
                    box(o, 0f, 0.12f, 0f, 0.17f, 0.1f, 0.09f)
                    listOf(-1f, 1f).forEach { sd ->
                        box(o, sd * 0.28f, 0.42f, 0f, 0.05f, 0.14f, 0.05f)
                        box(o, sd * 0.3f, 0.14f, 0f, 0.045f, 0.13f, 0.045f)
                        box(o, sd * 0.1f, -0.2f, 0f, 0.07f, 0.2f, 0.07f)
                        box(o, sd * 0.1f, -0.6f, 0f, 0.06f, 0.19f, 0.06f)
                        box(o, sd * 0.1f, -0.83f, 0.05f, 0.05f, 0.03f, 0.1f)
                    }
                }
            }
            return o
        }
    }

    /** خطوط ثنائية الأبعاد [x0,y0,x1,y1] بإحداثيات المشهد، بمنظور. */
    fun segments2d(w: Float, h: Float): List<FloatArray> {
        val ya = Math.toRadians(yaw.toDouble()); val pa = Math.toRadians(pitch.toDouble())
        val (cyw, syw) = cos(ya).toFloat() to sin(ya).toFloat(); val (cp, sp) = cos(pa).toFloat() to sin(pa).toFloat()
        val dist = 4f; val k = minOf(w, h) * size
        fun pr(x: Float, y: Float, z: Float): Pair<Float, Float> {
            val x1 = x * cyw + z * syw; val z1 = -x * syw + z * cyw
            val y2 = y * cp - z1 * sp; val z2 = y * sp + z1 * cp
            val s = dist / (dist + z2)
            return (w * cx + x1 * s * k) to (h * cy - y2 * s * k)
        }
        return model(kind).map { g -> val a = pr(g[0], g[1], g[2]); val b = pr(g[3], g[4], g[5]); floatArrayOf(a.first, a.second, b.first, b.second) }
    }
}

/** يطبع المرجع خطوط حقيقية بطبقة جديدة خفيفة (تكدر تخفيها أو تمسحها بعدين). */
fun WorkState.stampRef3d() = run {
    val r = ref3d ?: return@run
    val s = project.summary
    val segs = r.segments2d(s.width.toFloat(), s.height.toFloat())
    project.begin()
    try {
        val res = project.exec(cmd("add_layer", "name" to "مرجع ${Ref3D.KINDS[r.kind]}")) as? JSONObject
        val lid = res?.optLong("id")?.takeIf { it > 0 } ?: project.summary.layers.last().id
        val strokes = JSONArray(segs.map { g ->
            JSONObject().put("id", 0).put("color", 0xFF7A4CC2L).put("width", 1.5).put("brush", "pen").put("opacity", 0.55)
                .put("points", JSONArray(listOf(JSONObject().put("x", g[0].toDouble()).put("y", g[1].toDouble()).put("p", 1.0), JSONObject().put("x", g[2].toDouble()).put("y", g[3].toDouble()).put("p", 1.0))))
                .put("closed", false).put("fill", JSONObject.NULL)
        })
        project.exec(cmd("add_strokes", "layer" to lid, "frame" to frame, "strokes" to strokes))
        layerId = lid
    } finally { project.commit() }
    message = "انطبع المرجع بطبقة لوحده — ارسم فوكه بطبقة ثانية"
}

@Composable
fun Ref3DDialog(st: WorkState, onDismiss: () -> Unit) {
    val r = st.ref3d ?: Ref3D().also { st.ref3d = it }
    AlertDialog(onDismissRequest = onDismiss, title = { Text("مرجع ثلاثي الأبعاد") },
        text = { Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                Ref3D.KINDS.forEachIndexed { i, n -> FilterChip(r.kind == i, { st.ref3d = r.copy(kind = i) }, { Text(n, fontSize = 12.sp) }) }
            }
            LabeledSlider("لف يمين/يسار", r.yaw, -180f..180f, "${r.yaw.toInt()}°") { st.ref3d = r.copy(yaw = it) }
            LabeledSlider("ميلان فوك/جوه", r.pitch, -90f..90f, "${r.pitch.toInt()}°") { st.ref3d = r.copy(pitch = it) }
            LabeledSlider("الحجم", r.size, 0.1f..1.2f, "${(r.size * 100).toInt()}٪") { st.ref3d = r.copy(size = it) }
            LabeledSlider("يمين/يسار", r.cx, 0f..1f, "${(r.cx * 100).toInt()}") { st.ref3d = r.copy(cx = it) }
            LabeledSlider("فوك/جوه", r.cy, 0f..1f, "${(r.cy * 100).toInt()}") { st.ref3d = r.copy(cy = it) }
            Text("المرجع يبين فوك اللوحة بس وما ينحفظ بالرسم، إلا إذا طبعته.", fontSize = 12.sp)
        } },
        confirmButton = { Row {
            TextButton({ st.stampRef3d(); onDismiss() }) { Text("اطبعه بطبقة") }
            TextButton(onDismiss) { Text("تمام") }
        } },
        dismissButton = { TextButton({ st.ref3d = null; onDismiss() }) { Text("شيله") } })
}
