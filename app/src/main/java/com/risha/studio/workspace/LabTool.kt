package com.risha.studio.workspace

import android.graphics.Canvas
import android.graphics.Paint
import com.risha.studio.engine.obj
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin

/** أدوات تشتغل باللمس على الرسمة نفسها (لوحة «ميزات ريشة»). */
enum class Lab(val label: String, val hint: String) {
    Dot("نقطة لون", "المس داخل أي شكل ملوّن: تنحط نقطة باللون الحالي وتذوب ويا لونه"),
    Contour("خطوط حول الوجه", "ارسم خط حول العين أو الفم أو الوجه. كل خط يصير نقاط تسحبها"),
    Warp("سحب النقاط", "اسحب نقطة، أو حوّط كم نقطة وحركهم سوه. ينحفظ مفتاح بهالإطار"),
    Curver("سحب المنحني", "اسحب نقاط المنحني: الرسم كله ينثني وياه. ينحفظ مفتاح بهالإطار"),
    Turn("لفّة مجسمة", "اسحب يمين ويسار وفوگ وجوه: الرسمة تلف كأنها كرة"),
    Solid("تدوير المجسم", "اسحب حتى تدوّر المجسم. ينحفظ مفتاح بهالإطار"),
    Swing("اسحب الشخصية حيّة", "المس عظمة واسحب: الشعر والذيل والملابس يتهزون وياك"),
    Throw("ارمي الجسم", "اسحب من الجسم لجهة الرمية: كل ما تطول السحبة تقوى"),
}

/** نقاط شكل حرة فوق الطبقة، بمكانها الظاهر بالإطار. */
class LabPoints(val pts: List<FloatArray>, val loops: List<Int>, val curve: Boolean)

class LabInput(private val st: WorkState) {
    private var x0 = 0f; private var y0 = 0f; private var lx = 0f; private var ly = 0f
    private var base: List<FloatArray> = emptyList()
    private var moving = false; private var lasso = false; private var txn = false
    private var yaw = 0f; private var pitch = 0f
    private val line = ArrayList<Float>()
    private val main = android.os.Handler(android.os.Looper.getMainLooper())

    private fun tol(px: Float) = px / st.view.scale
    private fun begin() { st.run { st.project.begin() }; txn = true }
    private fun commit() { if (txn) { st.run { st.project.commit() }; txn = false } }

    fun down(l: Lab, x: Float, y: Float): Boolean {
        x0 = x; y0 = y; lx = x; ly = y; moving = false; lasso = false; line.clear()
        val layer = st.layerId
        when (l) {
            Lab.Dot -> {
                st.run { st.project.call("color_dot", obj("layer" to layer, "frame" to st.frame, "x" to x, "y" to y, "r" to st.labSize, "color" to (st.color.toLong() and 0xFFFFFFFFL))) }
                return false
            }
            Lab.Contour -> { line += x; line += y; return true }
            Lab.Warp, Lab.Curver -> {
                val p = st.labPoints() ?: run { st.message = if (l == Lab.Warp) "ارسم خط حول الجزء أول" else "حط منحني على الطبقة أول"; return false }
                base = p.pts
                val hit = p.pts.indices.minByOrNull { hypot(p.pts[it][0] - x, p.pts[it][1] - y) }?.takeIf { hypot(p.pts[it][0] - x, p.pts[it][1] - y) < tol(28f) }
                if (hit != null) { if (hit !in st.labSel) st.labSel = setOf(hit); moving = true; begin() }
                else { lasso = true; line += x; line += y }
                return true
            }
            Lab.Turn -> {
                val o = info(layer) ?: return false
                val t = o.optJSONObject("turn") ?: run { st.message = "شغّل «لفّة مجسمة» على الطبقة أول"; return false }
                t.getJSONArray("now").let { yaw = it.getDouble(0).toFloat(); pitch = it.getDouble(1).toFloat() }
                begin(); return true
            }
            Lab.Solid -> {
                val t = info(layer)?.optJSONObject("solid") ?: run { st.message = "اختار طبقة مجسم أول"; return false }
                t.getJSONArray("now").let { yaw = it.getDouble(0).toFloat(); pitch = it.getDouble(1).toFloat() }
                begin(); return true
            }
            Lab.Swing -> {
                val hit = st.project.query("pick_bone", obj("frame" to st.frame, "x" to x, "y" to y, "tol" to tol(60f))) as? JSONObject ?: return false
                st.selBone = hit.getLong("bone"); begin(); Swinging.start(st); moving = true; return true
            }
            Lab.Throw -> { line += x; line += y; return true }
        }
    }

    private fun info(layer: Long) = st.project.query("layer_plus", obj("layer" to layer, "frame" to st.frame)) as? JSONObject

    fun move(l: Lab, x: Float, y: Float) {
        when (l) {
            Lab.Dot -> {}
            Lab.Contour -> { if (hypot(x - lx, y - ly) < tol(2f)) return; line += x; line += y; st.preview = PreviewStroke(line.toFloatArray(), 0xFF16B8C8.toInt(), tol(3f)) }
            Lab.Warp, Lab.Curver -> if (moving) {
                val sel = st.labSel
                val now = base.mapIndexed { i, p -> if (i in sel) floatArrayOf(p[0] + x - x0, p[1] + y - y0) else p }
                st.labKey(l, now, false)
            } else if (lasso) { if (hypot(x - lx, y - ly) < tol(2f)) return; line += x; line += y; st.preview = PreviewStroke(line.toFloatArray(), 0xFF2EA8E6.toInt(), tol(2f), 1f, true, 0, true) }
            Lab.Turn -> {
                val w = st.project.summary.width.toFloat()
                yaw = (yaw + (x - lx) / w * 220f).coerceIn(-80f, 80f); pitch = (pitch + (y - ly) / w * 220f).coerceIn(-80f, 80f)
                st.run { st.project.call("turn_key", obj("layers" to JSONArray(st.labLayers()), "frame" to st.frame, "yaw" to yaw, "pitch" to pitch), touch = false); st.live() }
            }
            Lab.Solid -> {
                val w = st.project.summary.width.toFloat(); yaw += (x - lx) / w * 300f; pitch = (pitch + (y - ly) / w * 300f).coerceIn(-89f, 89f)
                st.run { st.project.call("solid_key", obj("layer" to st.layerId, "frame" to st.frame, "yaw" to yaw, "pitch" to pitch), touch = false); st.live() }
            }
            Lab.Swing -> Swinging.to(x, y)
            Lab.Throw -> st.preview = PreviewStroke(floatArrayOf(x0, y0, x, y), 0xFFFF8A1E.toInt(), tol(5f))
        }
        lx = x; ly = y
    }

    fun up(l: Lab) {
        st.preview = null
        when (l) {
            Lab.Contour -> if (line.size >= 8) {
                st.labLoops = st.labLoops + JSONArray((0 until line.size / 2).map { JSONArray(listOf(line[it * 2].toDouble(), line[it * 2 + 1].toDouble())) })
                if (!st.run { st.project.call("warp_add", obj("layer" to st.layerId, "frame" to st.frame, "loops" to JSONArray(st.labLoops))) }) st.labLoops = st.labLoops.dropLast(1)
            }
            Lab.Warp, Lab.Curver -> if (moving) commit() else if (lasso) {
                val poly = line.toFloatArray()
                st.labSel = if (poly.size < 6) emptySet() else base.indices.filter { inside(base[it][0], base[it][1], poly) }.toSet()
                st.live()
            }
            Lab.Turn, Lab.Solid -> commit()
            Lab.Swing -> if (moving) { txn = false; Swinging.release(st) }
            Lab.Throw -> if (hypot(lx - x0, ly - y0) > tol(12f)) {
                val hit = st.labBodies.keys.minByOrNull { b -> st.layerBox(b)?.let { hypot((it[0] + it[2]) / 2 - x0, (it[1] + it[3]) / 2 - y0) } ?: Float.MAX_VALUE }
                if (hit == null) st.message = "اختار الأجسام من اللوحة أول"
                else { st.labBodies = st.labBodies + (hit to st.labBodies.getValue(hit).copy(vx = (lx - x0) * 4f, vy = (ly - y0) * 4f, fixed = false)); st.runBodies() }
            }
            Lab.Dot -> {}
        }
        line.clear(); moving = false; lasso = false
    }

    fun cancel() { Swinging.stop(st); if (txn) { st.run { st.project.rollback() }; txn = false }; line.clear(); moving = false; lasso = false; st.preview = null }

    private fun inside(x: Float, y: Float, p: FloatArray): Boolean {
        var on = false; var j = p.size / 2 - 1
        for (i in 0 until p.size / 2) { val yi = p[i * 2 + 1]; val yj = p[j * 2 + 1]; if ((yi > y) != (yj > y) && x < (p[j * 2] - p[i * 2]) * (y - yi) / (yj - yi) + p[i * 2]) on = !on; j = i }
        return on
    }
}

/**
 * سحب حي: كل رسمة شاشة تاخذ مكان الإصبع والوقت الحقيقي، فالشعر والذيل والملابس يكملون اهتزازهم حتى بعد ما يوگف الإصبع.
 * مع التسجيل: الخط الزمني يمشي ويا الإيد وكل إطار ينحفظ، وتراجع واحد يرجع الكل.
 */
object Swinging : android.view.Choreographer.FrameCallback {
    private var st: WorkState? = null
    private var t0 = 0L; private var f0 = 0; private var x = 0f; private var y = 0f
    private var held = false; private var off = 0L; private var touched = false; private var last = -1
    val on get() = st != null

    fun start(s: WorkState) {
        stop(null); st = s; t0 = 0L; f0 = s.frame; held = true; touched = false; last = -1
        android.view.Choreographer.getInstance().postFrameCallback(this)
    }
    fun to(px: Float, py: Float) { x = px; y = py; touched = true }

    override fun doFrame(ns: Long) {
        val s = st ?: return
        if (t0 == 0L) t0 = ns
        val t = (ns - t0) / 1e9f
        step(s, t)
        if (!held && (ns - off) / 1e9f > 2.2f || s.lab != Lab.Swing) { stop(s); return }
        android.view.Choreographer.getInstance().postFrameCallback(this)
    }

    /** خطوة وحدة (تنادى من الشاشة، ومن الاختبار بوقت معلوم). */
    fun step(s: WorkState, t: Float) = s.run {
        if (held && s.labRecord) {
            val f = (f0 + t * s.project.summary.fps).toInt()
            if (f >= s.project.summary.frames) { s.message = "خلص الخط الزمني: زيد إطارات حتى تسجّل أطول"; release(s); return@run }
            if (f != s.frame) s.frame = f
        }
        if (held && touched && !(s.labRecord && s.frame == last && !moved())) {
            s.project.call("pose", obj("frame" to s.frame.toFloat(), "bone" to s.selBone, "x" to x, "y" to y, "mode" to s.poseMode.id, "setup" to false), touch = false); last = s.frame
        }
        s.project.call("swing", obj("t" to t), touch = false); s.live()
    }
    private var px = 0f; private var py = 0f
    private fun moved(): Boolean { val m = px != x || py != y; px = x; py = y; return m }

    fun release(s: WorkState) { if (!held) return; held = false; off = System.nanoTime(); s.run { s.project.commit() } }
    fun stop(s: WorkState?) {
        val o = s ?: st; st = null
        if (o != null && o.project.isOpen) runCatching { if (held) o.project.commit(); held = false; o.project.call("swing", JSONObject()) }
    }
}

/** جسم بفيزياء الأجسام. */
data class LabBody(val fixed: Boolean = false, val round: Boolean = false, val mass: Float = 1f, val vx: Float = 0f, val vy: Float = 0f)

fun WorkState.labLayers(): List<Long> = labPicked.filter { id -> project.summary.layers.any { it.id == id } }.ifEmpty { listOf(layerId) }

fun WorkState.labPoints(): LabPoints? {
    val curve = lab == Lab.Curver
    val o = runCatching { project.query("shape_points", obj("layer" to layerId, "frame" to frame)) as JSONObject }.getOrNull() ?: return null
    val a = o.optJSONArray(if (curve) "curver" else "warp") ?: return null
    val loops = if (curve) emptyList() else o.optJSONArray("loops")?.let { l -> (0 until l.length()).map { l.getInt(it) } }.orEmpty()
    return LabPoints((0 until a.length()).map { a.getJSONArray(it).let { p -> floatArrayOf(p.getDouble(0).toFloat(), p.getDouble(1).toFloat()) } }, loops, curve)
}

fun WorkState.labKey(l: Lab, pts: List<FloatArray>, touch: Boolean = true) = run {
    project.call("shape_key", obj("layer" to layerId, "what" to if (l == Lab.Curver) "curver" else "warp", "at" to frame, "frame" to frame,
        "pts" to JSONArray(pts.map { JSONArray(listOf(it[0].toDouble(), it[1].toDouble())) })), touch = touch)
    if (!touch) live()
}

/** تكبير أو تدوير النقاط المختارة حول مركزها (أو كلها إذا ماكو تحديد). */
fun WorkState.labTransform(l: Lab, k: Float, deg: Float) {
    val p = labPoints()?.pts ?: return
    val sel = labSel.filter { it < p.size }.ifEmpty { p.indices.toList() }.toSet()
    val cx = sel.map { p[it][0] }.average().toFloat(); val cy = sel.map { p[it][1] }.average().toFloat()
    val a = Math.toRadians(deg.toDouble()); val c = cos(a).toFloat() * k; val s = sin(a).toFloat() * k
    labKey(l, p.mapIndexed { i, q -> if (i in sel) floatArrayOf(cx + (q[0] - cx) * c - (q[1] - cy) * s, cy + (q[0] - cx) * s + (q[1] - cy) * c) else q })
}

/** صندوق الطبقة الظاهر بالإطار الحالي. */
fun WorkState.layerBox(id: Long): FloatArray? = runCatching { project.query("bbox", obj("frame" to frame.toFloat(), "layer" to id, "ids" to JSONArray())) as? JSONArray }.getOrNull()
    ?.let { a -> FloatArray(4) { a.getDouble(it).toFloat() } }

fun WorkState.runBodies() = run {
    if (labBodies.isEmpty()) throw com.risha.studio.engine.EngineError("اختار الأجسام أول")
    val last = project.summary.frames - 1
    if (last - frame < 2) throw com.risha.studio.engine.EngineError("ارجع لإطار أبكر: الفيزياء تبدي من الإطار الحالي")
    val b = JSONArray(labBodies.map { (id, v) -> obj("layer" to id, "fixed" to v.fixed, "round" to v.round, "mass" to v.mass, "vx" to v.vx, "vy" to v.vy) })
    val a = obj("bodies" to b, "from" to frame, "to" to last, "gravity" to labGravity * 1400f, "walls" to labWalls)
    project.call("bodies_run", a)
    message = "انحسبت الفيزياء على ${labBodies.size} جسم. اضغط تشغيل وشوفها، وكل حركة صارت مفاتيح تكدر تعدلها"
}

object LabOverlay {
    fun draw(c: Canvas, st: WorkState, fill: Paint, line: Paint) {
        val l = st.lab ?: return; val s = st.view.scale
        if (l != Lab.Warp && l != Lab.Curver && l != Lab.Contour) return
        val p = st.labPoints() ?: return
        line.pathEffect = null; line.color = 0xFF16B8C8.toInt(); line.alpha = 230; line.strokeWidth = 2f / s
        if (p.curve) for (i in 1 until p.pts.size) c.drawLine(p.pts[i - 1][0], p.pts[i - 1][1], p.pts[i][0], p.pts[i][1], line)
        else { var a = 0; p.loops.forEach { n -> for (i in 0 until n - 1) c.drawLine(p.pts[a + i][0], p.pts[a + i][1], p.pts[a + i + 1][0], p.pts[a + i + 1][1], line); a += n } }
        val r = (if (p.curve) 9f else 6f) / s
        p.pts.forEachIndexed { i, q -> fill.color = if (i in st.labSel) 0xFFFFC93C.toInt() else -1; fill.alpha = 255; c.drawCircle(q[0], q[1], r, fill); c.drawCircle(q[0], q[1], r, line) }
        val sel = st.labSel.filter { it < p.pts.size }
        if (sel.size > 1) {
            line.color = 0xFFFFC93C.toInt(); line.strokeWidth = 1.5f / s; val m = 12f / s
            c.drawRect(sel.minOf { p.pts[it][0] } - m, sel.minOf { p.pts[it][1] } - m, sel.maxOf { p.pts[it][0] } + m, sel.maxOf { p.pts[it][1] } + m, line)
        }
    }
}
