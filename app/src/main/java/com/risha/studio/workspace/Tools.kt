package com.risha.studio.workspace

import com.risha.studio.engine.cmd
import com.risha.studio.engine.obj
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin

/** يحوّل لمسات اللوحة إلى أوامر حقيقية في النواة حسب الوضع والأداة. */
class ToolController(private val st: WorkState) : CanvasInput {
    private val pts = ArrayList<Float>()      // x, y, p
    private var sx = 0f; private var sy = 0f   // نقطة البداية (مستند)
    private var lx = 0f; private var ly = 0f
    private var action = Action.None
    private var txn = false
    private var latIdx = 0
    private var hookId = 0L

    private enum class Action { None, Sculpt, Stroke, Erase, Lasso, Shape, MoveSel, SelectLasso, BoneAdd, BonePose, MeshRigid, Lattice, Hook, Pen, Lab }
    private val lab = LabInput(st)


    /** نقطة اللمس بإحداثيات المشهد، محصورة داخل الورقة: الرسم والسحب ما يطلعون برا الخلفية أبداً. */
    private fun doc(x: Float, y: Float): Pair<Float, Float> {
        val (a, b) = st.view.toDoc(x, y)
        val s = st.project.summary
        return st.toScene(a.coerceIn(0f, s.width.toFloat()), b.coerceIn(0f, s.height.toFloat()))
    }
    /** نقطة اللمس الحقيقية بالمشهد (بدون حصر). */
    private fun free(x: Float, y: Float): Pair<Float, Float> { val (a, b) = st.view.toDoc(x, y); return st.toScene(a, b) }
    private fun tol(px: Float) = px / (st.view.scale * st.cameraZoom)
    /** الإصبع برا الورقة (على الأشرطة الفارغة حواليها). */
    private fun outside(x: Float, y: Float): Boolean {
        val (a, b) = st.view.toDoc(x, y); val s = st.project.summary
        return a < 0f || b < 0f || a > s.width || b > s.height
    }

    /** إذا الطبقة الحالية صورة أو مقفلة أو مخفية: ننتقل لأعلى طبقة رسم صالحة، وإذا ماكو نسوي وحدة جديدة فوق كلشي. */
    private fun drawableLayer(): Boolean {
        val l = st.layer
        if (l != null && l.kind == "draw" && !l.locked && l.visible) return true
        val ok = st.project.summary.layers.lastOrNull { it.kind == "draw" && !it.locked && it.visible }
        if (ok != null) { st.layerId = ok.id; return true }
        st.run {
            val r = st.project.exec(cmd("add_layer", "name" to "رسم")) as? JSONObject
            r?.optLong("id")?.takeIf { it > 0 }?.let { st.layerId = it } ?: run { st.layerId = st.project.summary.layers.last().id }
        }
        return st.layer?.kind == "draw"
    }

    /** كل لمسة محمية: أي خطأ بالأداة يطلع رسالة وتنلغي الحركة الجارية، والتطبيق ما ينغلق. */
    private inline fun <T> safe(fallback: T, block: () -> T): T = try { block() } catch (e: Throwable) {
        if (e is VirtualMachineError && e !is OutOfMemoryError) throw e
        android.util.Log.w("Risha", "tool error", e)
        if (txn) { runCatching { st.project.rollback() }; txn = false }
        action = Action.None; pts.clear(); st.preview = null; st.dragDx = 0f; st.dragDy = 0f
        st.message = "صار خطأ بالأداة وانلغت الحركة: " + (e.message ?: e.javaClass.simpleName)
        fallback
    }
    /** منحني ضغط القلم (الإصبع ضغطه 1 فما يتأثر). */
    private fun curve(p: Float) = if (st.penGamma == 1f) p else Math.pow(p.coerceIn(0f, 1f).toDouble(), st.penGamma.toDouble()).toFloat().coerceAtLeast(0.05f)
    override val wantsHistory get() = action == Action.Stroke || action == Action.Erase || action == Action.Lasso || action == Action.SelectLasso || action == Action.Sculpt || action == Action.Lab
    override fun down(x: Float, y: Float, p: Float, stylus: Boolean): Boolean = safe(false) { downImpl(x, y, curve(p), stylus) }
    override fun move(x: Float, y: Float, p: Float) = safe(Unit) { moveImpl(x, y, curve(p)) }
    override fun up() = safe(Unit) { val line = action == Action.Stroke && pts.size >= 6; upImpl(); if (line && st.pathDraw != null) st.finishPathDraw() }

    private fun downImpl(x: Float, y: Float, p: Float, stylus: Boolean): Boolean {
        if (st.playing) st.playing = false
        val (dx, dy) = doc(x, y)
        // للمس الأشياء الموجودة (عظام وخطوط قديمة برا الورقة) نستعمل النقطة الحقيقية
        val (rx, ry) = free(x, y)
        sx = dx; sy = dy; lx = dx; ly = dy
        pts.clear()
        action = Action.None
        st.lab?.let { l -> if (lab.down(l, rx, ry)) { action = Action.Lab; return true }; return false }
        if (st.latticeEdit) {
            val o = st.project.call("lattice_points", obj("layer" to st.layerId, "frame" to st.frame), touch = false) as? JSONObject
            val a = o?.optJSONArray("points")
            if (a != null) {
                var best = -1; var bd = tol(30f)
                for (i in 0 until a.length()) { val d = st.dist(a.getJSONArray(i).getDouble(0).toFloat(), a.getJSONArray(i).getDouble(1).toFloat(), dx, dy); if (d < bd) { bd = d; best = i } }
                if (best >= 0) { latIdx = best; action = Action.Lattice; begin(); return true }
            }
            return false
        }
        if (st.meshRigid && st.layer?.kind == "image") {
            action = Action.MeshRigid; begin()
            st.run { st.project.call("mesh_rigid", obj("layer" to st.layerId, "x" to dx, "y" to dy, "r" to tol(40f), "amount" to 0.4f)) }
            return true
        }
        when (st.mode) {
            Mode.Draw -> when (st.tool) {
                Tool.Brush -> {
                    if (!drawableLayer()) return false
                    // اللمسة برا الورقة ما ترسم خط على الحافة؛ الخط يبدي من يدخل الإصبع للورقة
                    action = Action.Stroke; if (!outside(x, y)) { pts += listOf(dx, dy, p); updateStrokePreview() }
                }
                Tool.Eraser -> { if (!drawableLayer()) return false; action = Action.Erase; begin(); erase(dx, dy) }
                Tool.Fill -> { if (!drawableLayer()) return false; action = Action.Lasso; pts += listOf(dx, dy, 1f) }
                Tool.Line, Tool.Rect, Tool.Ellipse -> { if (!drawableLayer()) return false; action = Action.Shape }
                Tool.Picker -> { st.color = st.sample(dx, dy); return false }
                Tool.Bucket -> { if (!drawableLayer()) return false; st.run {
                    st.project.call("bucket_fill", obj("layer" to st.layerId, "frame" to st.frame.toFloat(), "x" to dx, "y" to dy, "gap" to st.fillGap, "ref_all" to st.fillRefAll,
                        "color" to (st.color.toLong() and 0xFFFFFFFFL))); st.rememberColor() }; return false }
                Tool.Text -> { st.textAt = dx to dy; return false }
                Tool.Pen -> {
                    if (!drawableLayer()) return false
                    val f = st.penPts.firstOrNull()
                    // لمسة على أول نقطة تسكّر الشكل
                    if (f != null && st.penPts.size >= 3 && kotlin.math.hypot(f.first - dx, f.second - dy) < tol(18f)) { st.penCommit(closed = true, filled = st.penFill); return false }
                    st.penPts.add(dx to dy); action = Action.Pen; st.penPreview()
                }
                Tool.HideEdge -> { if (!drawableLayer()) return false; st.run {
                    st.project.call("hide_edge", obj("layer" to st.layerId, "frame" to st.frame.toFloat(), "x" to dx, "y" to dy, "r" to tol(18f))) }; return false }
                Tool.Cut -> { if (!drawableLayer()) return false; st.run {
                    st.project.call(if (st.trimMode) "trim_stroke" else "cut_stroke", obj("layer" to st.layerId, "frame" to st.frame.toFloat(), "x" to dx, "y" to dy, "tol" to tol(24f))) }; return false }
                Tool.Hook -> {
                    // خطاف: المس قرب خطاف موجود حتى تحركه بهالإطار، أو بمكان فارغ حتى تسوي خطاف جديد
                    if (st.layer == null) return false
                    val o = st.project.call("hooks", obj("layer" to st.layerId, "frame" to st.frame), touch = false) as? JSONObject
                    val a = o?.optJSONArray("hooks")
                    var best = 0L; var bd = tol(30f)
                    if (a != null) for (i in 0 until a.length()) { val h = a.getJSONObject(i); val d = st.dist(h.getDouble("x").toFloat(), h.getDouble("y").toFloat(), dx, dy); if (d < bd) { bd = d; best = h.getLong("id") } }
                    begin()
                    if (best == 0L) { st.run { best = (st.project.call("hook_add", obj("layer" to st.layerId, "frame" to st.frame, "x" to dx, "y" to dy)) as JSONObject).getLong("id") }
                        st.message = "انعمل خطاف. حركه بكل إطار حسب الرسمة، واربط بيه طبقة ثانية من لوحة الطبقات" }
                    else st.run { st.project.call("hook_set", obj("layer" to st.layerId, "hook" to best, "frame" to st.frame, "x" to dx, "y" to dy)) }
                    hookId = best; action = Action.Hook
                }
                Tool.Smooth, Tool.Magnet, Tool.Thicken, Tool.Thin, Tool.Smudge -> { if (!drawableLayer()) return false; action = Action.Sculpt; begin(); sculpt(dx, dy, 0f, 0f) }
                Tool.Select -> {
                    val b = st.selBox
                    if (b != null && dx in b[0] - tol(20f)..b[2] + tol(20f) && dy in b[1] - tol(20f)..b[3] + tol(20f)) {
                        action = Action.MoveSel
                    } else {
                        val hit = st.project.query("pick", obj("frame" to st.frame.toFloat(), "x" to rx, "y" to ry, "tol" to tol(14f))) as? JSONObject
                        if (hit != null && hit.optLong("stroke") > 0) {
                            st.layerId = hit.getLong("layer")
                            st.selIds = listOf(hit.getLong("stroke")); st.refreshBox()
                            action = Action.MoveSel
                        } else {
                            st.clearSelection(); action = Action.SelectLasso; pts += listOf(dx, dy, 1f)
                        }
                    }
                }
            }
            Mode.Rig, Mode.Animate -> {
                if (st.mode == Mode.Rig && st.rigTool == RigTool.Add) { action = Action.BoneAdd; return true }
                val hit = st.project.query("pick_bone", obj("frame" to st.frame.toFloat(), "x" to rx, "y" to ry, "tol" to tol(36f)).apply { if (st.mode == Mode.Animate) { st.cachedBones(st.frame); put("only", org.json.JSONArray(st.shownBones)) } }) as? JSONObject
                if (hit == null) { st.selBone = null; return false }
                st.selBone = hit.getLong("bone")
                action = Action.BonePose; begin()
            }
        }
        return true
    }

    private fun moveImpl(x: Float, y: Float, p: Float) {
        val (dx, dy) = doc(x, y)
        when (action) {
            Action.Stroke -> {
                val out = outside(x, y)
                if (pts.isEmpty()) { if (!out) { pts += listOf(dx, dy, p); updateStrokePreview() }; lx = dx; ly = dy; return }
                if (out) { // طلع من الورقة: الخط يخلص عند الحافة، وإذا رجع يبدي خط جديد
                    pts += listOf(dx, dy, p); updateStrokePreview(); upImpl(); action = Action.Stroke; return
                }
                // مثبّت الخط: متوسط متحرك أسي حسب القوة
                val k = 1f - st.stabilizer * 0.85f
                val px = pts[pts.size - 3]; val py = pts[pts.size - 2]
                val nx = px + (dx - px) * k; val ny = py + (dy - py) * k
                if (abs(nx - px) + abs(ny - py) < tol(0.8f)) return
                pts += listOf(nx, ny, p); updateStrokePreview()
            }
            Action.Erase -> erase(dx, dy)
            Action.Sculpt -> { if (abs(dx - lx) + abs(dy - ly) < tol(1f)) return; sculpt(dx, dy, dx - lx, dy - ly) }
            Action.Lasso, Action.SelectLasso -> {
                if (abs(dx - lx) + abs(dy - ly) < tol(2f)) return
                pts += listOf(dx, dy, 1f)
                st.preview = PreviewStroke(flat(), if (action == Action.Lasso) st.color else 0xFF2EA8E6.toInt(), tol(2f), 1f, true,
                    if (action == Action.Lasso) st.color else 0, action == Action.SelectLasso)
            }
            Action.Shape -> { lx = dx; ly = dy; st.preview = PreviewStroke(shapePts(dx, dy).let { flatOf(it) }, st.color, st.size, st.opacity, st.tool != Tool.Line) }
            Action.MoveSel -> { st.dragDx = dx - sx; st.dragDy = dy - sy; st.redraw() }
            Action.BoneAdd -> st.preview = PreviewStroke(floatArrayOf(sx, sy, dx, dy), 0xFF9B2C7A.toInt(), tol(4f))
            Action.BonePose -> st.run {
                // بدون تحديث الواجهة كلها بكل حركة إصبع: اللوحة بس، والباقي بالإفلات
                st.project.call("pose", obj("frame" to st.frame.toFloat(), "bone" to st.selBone, "x" to dx, "y" to dy,
                    "mode" to st.poseMode.id, "setup" to (st.mode == Mode.Rig)), touch = false)
                st.live()
            }
            Action.MeshRigid -> st.run { st.project.call("mesh_rigid", obj("layer" to st.layerId, "x" to dx, "y" to dy, "r" to tol(40f), "amount" to 0.25f), touch = false); st.live() }
            Action.Hook -> st.run { st.project.call("hook_set", obj("layer" to st.layerId, "hook" to hookId, "frame" to st.frame, "x" to dx, "y" to dy), touch = false); st.live() }
            Action.Lattice -> st.run { st.project.call("lattice_move", obj("layer" to st.layerId, "frame" to st.frame, "index" to latIdx, "dx" to dx - lx, "dy" to dy - ly), touch = false); st.live() }
            Action.Pen -> { if (st.penPts.isNotEmpty()) { st.penPts[st.penPts.size - 1] = dx to dy; st.penPreview() } }
            Action.Lab -> { val (rx, ry) = free(x, y); st.lab?.let { lab.move(it, rx, ry) } }
            Action.None -> {}
        }
        lx = dx; ly = dy
    }

    private fun upImpl() {
        val a = action; action = Action.None
        when (a) {
            Action.Stroke -> {
                if (pts.size < 3) { pts.clear(); st.preview = null; return }
                if (st.rulerCapture) {
                    // هالخط يصير المسطرة المنحنية بدل ما ينرسم
                    st.curveRuler = FloatArray(pts.size / 3 * 2).also { o -> for (i in 0 until pts.size / 3) { o[2 * i] = pts[3 * i]; o[2 * i + 1] = pts[3 * i + 1] } }
                    st.rulerCapture = false; st.preview = null; pts.clear(); st.message = "صارت المسطرة جاهزة: ارسم يمها والخط يمشي عليها"
                    return
                }
                if (pts.size == 3) pts += listOf(pts[0] + 0.01f, pts[1], pts[2])
                val b = st.brushPreset
                // الخط الذكي: نعدّل الشكل المرسوم باليد قبل ما ينحفظ
                var closedShape = false
                if (st.smartStroke && pts.size >= 12) runCatching {
                    val arr = JSONArray(pts.chunked(3).map { JSONObject().put("x", it[0].toDouble()).put("y", it[1].toDouble()).put("p", it[2].toDouble()) })
                    val r = st.project.call("recognize_shape", JSONObject().put("points", arr), touch = false) as? JSONObject
                    if (r != null) {
                        val np = r.getJSONArray("points")
                        pts.clear()
                        for (i in 0 until np.length()) { val o = np.getJSONObject(i); pts += listOf(o.getDouble("x").toFloat(), o.getDouble("y").toFloat(), o.getDouble("p").toFloat()) }
                        closedShape = r.optBoolean("closed")
                        if (closedShape && b != null) pts += listOf(pts[0], pts[1], pts[2])
                    }
                }
                val variants = symmetric(ruled(pts.chunked(3)))
                // الرسم على كذا إطار: نضيف خلية لكل إطار ما عنده رسمة خاصة بيه
                val frames = (0 until st.multiFrames.coerceAtLeast(1)).map { st.frame + it }.filter { it < st.project.summary.frames }
                val group = variants.size > 1 || frames.size > 1
                if (group) st.run { st.project.begin() }
                frames.forEach { f ->
                    if (f != st.frame && st.layer?.cells?.none { it.frame == f } == true) st.run { st.project.exec(cmd("add_cell", "layer" to st.layerId, "frame" to f, "copy" to false)) }
                    variants.forEach { v ->
                        if (b == null) addStroke(v, closed = closedShape, fill = null, frame = f)
                        else st.run {
                            val list = Brushes.strokes(b, v, st.color, st.size / b.size, st.opacity / b.opacity, (pts.size * 7919 + f))
                            if (list.isNotEmpty()) st.project.exec(cmd("add_strokes", "layer" to st.layerId, "frame" to f, "strokes" to JSONArray(list)))
                        }
                    }
                }
                if (group) st.run { st.project.commit() }
                if (frames.size > 1) st.message = "انرسم الخط على ${frames.size} إطار"
                st.rememberColor()
            }
            Action.Erase, Action.Sculpt -> commit()
            Action.Lasso -> if (pts.size >= 9) symGroup(pts.chunked(3)) { addStroke(it, closed = true, fill = st.color, width = 1f, brush = "marker") }
            Action.Shape -> if (abs(lx - sx) + abs(ly - sy) > tol(4f)) symGroup(shapePts(lx, ly).map { listOf(it.first, it.second, 1f) }) { addStroke(it, st.tool != Tool.Line, null) }
            Action.SelectLasso -> if (pts.size >= 9) st.run {
                val poly = JSONArray(pts.chunked(3).map { JSONArray(listOf(it[0], it[1])) })
                val r = st.project.query("lasso", obj("frame" to st.frame.toFloat(), "layer" to st.layerId, "poly" to poly)) as JSONArray
                st.selIds = (0 until r.length()).map { r.getLong(it) }
                if (st.selIds.isEmpty()) st.message = "لا توجد خطوط داخل اللاسو في الطبقة الحالية"
                st.refreshBox()
            }
            Action.MoveSel -> {
                val ddx = st.dragDx; val ddy = st.dragDy
                st.dragDx = 0f; st.dragDy = 0f
                if (abs(ddx) + abs(ddy) > tol(1f)) st.transformSelection(floatArrayOf(1f, 0f, 0f, 1f, ddx, ddy))
            }
            Action.BoneAdd -> if (st.dist(sx, sy, lx, ly) > tol(12f)) st.run {
                // الأب: العظمة التي يبدأ السحب قرب طرفها، وإلا العظمة المختارة
                val tip = st.boneTips().minByOrNull { st.dist(it.second, it.third, sx, sy) }?.takeIf { st.dist(it.second, it.third, sx, sy) < tol(30f) }
                val parent = tip?.first ?: st.selBone
                val r = st.project.call("add_bone_world", obj("parent" to parent, "x0" to sx, "y0" to sy, "x1" to lx, "y1" to ly)) as? JSONObject
                r?.optLong("id")?.takeIf { it > 0 }?.let { st.selBone = it }
            }
            Action.BonePose, Action.MeshRigid, Action.Lattice, Action.Hook -> commit()
            Action.Pen -> { pts.clear(); st.penPreview(); return }
            Action.Lab -> { st.lab?.let { lab.up(it) }; pts.clear(); return }
            Action.None -> {}
        }
        if (a == Action.Stroke || a == Action.Lasso || a == Action.Shape) st.ghost = st.preview
        pts.clear(); st.preview = null
    }

    override fun cancel() {
        if (action == Action.Lab) lab.cancel()
        if (txn) { st.run { st.project.rollback() }; txn = false }
        action = Action.None; pts.clear(); st.preview = null; st.dragDx = 0f; st.dragDy = 0f
    }

    private fun begin() { st.run { st.project.begin() }; txn = true }
    private fun commit() { if (txn) { st.run { st.project.commit() }; txn = false } }

    private fun erase(x: Float, y: Float) = st.run {
        st.project.call("erase", obj("layer" to st.layerId, "frame" to st.frame.toFloat(), "x" to x, "y" to y, "r" to st.size * 1.5f).apply { if (st.eraseSelected && st.selIds.isNotEmpty()) put("only", JSONArray(st.selIds)) })
    }

    /** الكيّ يشتغل على مكان الإصبع الحالي، والمغناطيس يسحب من المكان السابق بمقدار الحركة. */
    private fun sculpt(x: Float, y: Float, mx: Float, my: Float) = st.run {
        val mode = when (st.tool) { Tool.Smooth -> "smooth"; Tool.Magnet -> "magnet"; Tool.Thicken -> "thicken"; Tool.Smudge -> "smudge"; else -> "thin" }
        val drag = st.tool == Tool.Magnet || st.tool == Tool.Smudge
        val (cx, cy) = if (drag) (x - mx) to (y - my) else x to y
        if (drag && mx == 0f && my == 0f) return@run
        st.project.call("sculpt", obj("layer" to st.layerId, "frame" to st.frame.toFloat(), "x" to cx, "y" to cy, "r" to st.size * 2f,
            "mode" to mode, "dx" to mx, "dy" to my, "strength" to st.sculptStrength * 0.6f))
    }

    /** نسخ الخط حسب التناظر حول نص اللوحة. */
    private fun symmetric(p: List<List<Float>>): List<List<List<Float>>> {
        val cx = st.project.summary.width / 2f; val cy = st.project.summary.height / 2f
        fun map(f: (Float, Float) -> Pair<Float, Float>) = p.map { val (x, y) = f(it[0], it[1]); listOf(x, y, it[2]) }
        return when (val m = st.symmetry) {
            0 -> listOf(p)
            1 -> listOf(p, map { x, y -> 2 * cx - x to y })
            2 -> listOf(p, map { x, y -> x to 2 * cy - y })
            3 -> listOf(p, map { x, y -> 2 * cx - x to y }, map { x, y -> x to 2 * cy - y }, map { x, y -> 2 * cx - x to 2 * cy - y })
            else -> (0 until m).map { k ->
                val a = 2 * PI * k / m; val c = cos(a).toFloat(); val s = sin(a).toFloat()
                map { x, y -> cx + (x - cx) * c - (y - cy) * s to cy + (x - cx) * s + (y - cy) * c }
            }
        }
    }

    private fun symGroup(p: List<List<Float>>, add: (List<List<Float>>) -> Unit) {
        val v = symmetric(p)
        if (v.size > 1) st.run { st.project.begin() }
        v.forEach(add)
        if (v.size > 1) st.run { st.project.commit() }
    }

    private fun flat(): FloatArray = FloatArray(pts.size / 3 * 2).also { o -> for (i in 0 until pts.size / 3) { o[2 * i] = pts[3 * i]; o[2 * i + 1] = pts[3 * i + 1] } }
    private fun flatOf(l: List<Pair<Float, Float>>) = FloatArray(l.size * 2).also { o -> l.forEachIndexed { i, p -> o[2 * i] = p.first; o[2 * i + 1] = p.second } }

    private fun updateStrokePreview() {
        if (st.ruler == 0) {
            // بدون مسطرة: نقرا النقاط مباشرة بدون تقطيع قوائم (كان يبطّأ الخطوط الطويلة)
            val n = pts.size / 3
            st.preview = PreviewStroke(FloatArray(n * 2).also { o -> for (i in 0 until n) { o[2 * i] = pts[3 * i]; o[2 * i + 1] = pts[3 * i + 1] } }, st.color, st.size * 0.8f, st.opacity)
            return
        }
        val r = ruled(pts.chunked(3))
        st.preview = PreviewStroke(FloatArray(r.size * 2).also { o -> r.forEachIndexed { i, q -> o[2 * i] = q[0]; o[2 * i + 1] = q[1] } }, st.color, st.size * 0.8f, st.opacity)
    }

    /** المسطرة: الخط يلصق على أقرب اتجاه مسموح (متوازي أو نحو نقطة التلاشي) من نقطة بدايته. */
    private fun ruled(p: List<List<Float>>): List<List<Float>> {
        if (st.ruler == 4) return st.curveRuler?.takeIf { !st.rulerCapture }?.let { curveRuled(it, p) } ?: p
        if (st.ruler == 0 || p.size < 2) return p
        val sx = p[0][0]; val sy = p[0][1]
        val ex = p.last()[0] - sx; val ey = p.last()[1] - sy
        val len = kotlin.math.hypot(ex, ey)
        if (len < tol(6f)) return p
        val dir = st.rulerDirs(sx, sy).maxByOrNull { (dx, dy) -> abs(dx * ex + dy * ey) } ?: return p
        return p.map { q -> val t = (q[0] - sx) * dir.first + (q[1] - sy) * dir.second; listOf(sx + dir.first * t, sy + dir.second * t, q[2]) }
    }

    private fun shapePts(ex: Float, ey: Float): List<Pair<Float, Float>> = when (st.tool) {
        Tool.Line -> listOf(sx to sy, if (st.line45) {
            val a = kotlin.math.round(kotlin.math.atan2(ey - sy, ex - sx) / (PI.toFloat() / 4)) * (PI.toFloat() / 4)
            val d = kotlin.math.hypot(ex - sx, ey - sy); (sx + d * kotlin.math.cos(a)) to (sy + d * kotlin.math.sin(a))
        } else ex to ey)
        Tool.Rect -> listOf(sx to sy, ex to sy, ex to ey, sx to ey)
        else -> {
            val cx = (sx + ex) / 2; val cy = (sy + ey) / 2; val rx = abs(ex - sx) / 2; val ry = abs(ey - sy) / 2
            (0 until 64).map { i -> val t = 2 * PI * i / 64; (cx + rx * cos(t)).toFloat() to (cy + ry * sin(t)).toFloat() }
        }
    }

    private fun addStroke(p: List<List<Float>>, closed: Boolean, fill: Int?, width: Float = st.size, brush: String = st.brush.id, frame: Int = st.frame) = st.run {
        if (p.size < 2) return@run
        val arr = JSONArray(p.map { JSONObject().put("x", it[0].toDouble()).put("y", it[1].toDouble()).put("p", it[2].coerceIn(0.05f, 1f).toDouble()) })
        val s = JSONObject().put("id", 0).put("color", st.color.toLong() and 0xFFFFFFFFL).put("width", width.toDouble()).put("brush", brush)
            .put("opacity", st.opacity.toDouble()).put("points", arr).put("closed", closed)
            .put("fill", fill?.let { it.toLong() and 0xFFFFFFFFL } ?: JSONObject.NULL)
        st.project.exec(cmd("add_strokes", "layer" to st.layerId, "frame" to frame, "strokes" to JSONArray(listOf(s))))
    }

    @Suppress("unused") private fun bboxOf(l: List<Pair<Float, Float>>) =
        floatArrayOf(l.minOf { it.first }, l.minOf { it.second }, l.maxOf { it.first }, l.maxOf { it.second }).let { floatArrayOf(min(it[0], it[2]), min(it[1], it[3]), max(it[0], it[2]), max(it[1], it[3])) }
}
