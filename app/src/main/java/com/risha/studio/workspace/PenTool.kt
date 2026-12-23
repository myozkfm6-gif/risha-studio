package com.risha.studio.workspace

import com.risha.studio.engine.cmd
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.hypot

/** منحنى ناعم يمر بكل النقاط (Catmull-Rom مركزي حتى ما يسوي عقد): أداة القلم بالمنحنيات. */
fun penCurve(p: List<Pair<Float, Float>>, closed: Boolean, per: Int = 18): List<Pair<Float, Float>> {
    if (p.size < 2) return p
    val n = p.size
    fun at(i: Int) = if (closed) p[((i % n) + n) % n] else p[i.coerceIn(0, n - 1)]
    val out = ArrayList<Pair<Float, Float>>()
    val segs = if (closed) n else n - 1
    for (i in 0 until segs) {
        val p0 = at(i - 1); val p1 = at(i); val p2 = at(i + 1); val p3 = at(i + 2)
        // معاملات مركزية (alpha = 0.5)
        fun d(a: Pair<Float, Float>, b: Pair<Float, Float>) = Math.sqrt(hypot(b.first - a.first, b.second - a.second).toDouble()).toFloat().coerceAtLeast(1e-3f)
        val t0 = 0f; val t1 = t0 + d(p0, p1); val t2 = t1 + d(p1, p2); val t3 = t2 + d(p2, p3)
        for (k in 0 until per) {
            val t = t1 + (t2 - t1) * k / per
            fun lerp(a: Pair<Float, Float>, b: Pair<Float, Float>, ta: Float, tb: Float) =
                ((tb - t) / (tb - ta)).let { u -> (a.first * u + b.first * (1 - u)) to (a.second * u + b.second * (1 - u)) }
            val a1 = lerp(p0, p1, t0, t1); val a2 = lerp(p1, p2, t1, t2); val a3 = lerp(p2, p3, t2, t3)
            val b1 = lerp(a1, a2, t0, t2); val b2 = lerp(a2, a3, t1, t3)
            out += lerp(b1, b2, t1, t2)
        }
    }
    out += if (closed) p[0] else p.last()
    return out
}

fun WorkState.penPreview() {
    preview = if (penPts.size >= 2) penCurve(penPts, false).let { c -> PreviewStroke(FloatArray(c.size * 2).also { o -> c.forEachIndexed { i, q -> o[2 * i] = q.first; o[2 * i + 1] = q.second } }, color, size * 0.8f, opacity) } else null
    touch()
}

/** يحفظ منحنى القلم خط حقيقي (مفتوح أو مسكّر ومملوء). */
fun WorkState.penCommit(closed: Boolean, filled: Boolean) {
    if (penPts.size < (if (closed) 3 else 2)) { message = if (closed) "حط 3 نقاط على الأقل حتى تسكّر الشكل" else "حط نقطتين على الأقل"; return }
    val c = penCurve(penPts.toList(), closed)
    run {
        val arr = JSONArray(c.map { JSONObject().put("x", it.first.toDouble()).put("y", it.second.toDouble()).put("p", 1.0) })
        val col = color.toLong() and 0xFFFFFFFFL
        val s = JSONObject().put("id", 0).put("color", col).put("width", size.toDouble()).put("brush", brush.id).put("opacity", opacity.toDouble())
            .put("points", arr).put("closed", closed).put("fill", if (closed && filled) col else JSONObject.NULL)
        project.exec(cmd("add_strokes", "layer" to layerId, "frame" to frame, "strokes" to JSONArray(listOf(s))))
        rememberColor()
    }
    penPts.clear(); preview = null; touch()
}

/** يسقط النقطة على أقرب مكان بالمسطرة المنحنية: (النقطة، العمودي). */
fun nearestOnCurve(c: FloatArray, x: Float, y: Float): Pair<Pair<Float, Float>, Pair<Float, Float>> {
    var best = Float.MAX_VALUE; var bp = c[0] to c[1]; var bn = 0f to 1f
    var i = 0
    while (i + 3 < c.size) {
        val ax = c[i]; val ay = c[i + 1]; val bx = c[i + 2]; val by = c[i + 3]
        val dx = bx - ax; val dy = by - ay; val l2 = dx * dx + dy * dy
        val t = if (l2 > 0) (((x - ax) * dx + (y - ay) * dy) / l2).coerceIn(0f, 1f) else 0f
        val px = ax + dx * t; val py = ay + dy * t
        val d = (x - px) * (x - px) + (y - py) * (y - py)
        if (d < best) { best = d; bp = px to py; val l = Math.sqrt(l2.toDouble()).toFloat().coerceAtLeast(1e-4f); bn = (-dy / l) to (dx / l) }
        i += 2
    }
    return bp to bn
}

/** المسطرة المنحنية (French curve): الخط يلزق على حافة المسطرة، وإذا بديت بعيد عنها يمشي موازي إلها بنفس البعد. */
fun curveRuled(c: FloatArray, p: List<List<Float>>): List<List<Float>> {
    if (c.size < 4 || p.isEmpty()) return p
    val (p0, n0) = nearestOnCurve(c, p[0][0], p[0][1])
    val d0 = (p[0][0] - p0.first) * n0.first + (p[0][1] - p0.second) * n0.second
    return p.map { q -> val (pp, nn) = nearestOnCurve(c, q[0], q[1]); listOf(pp.first + nn.first * d0, pp.second + nn.second * d0, q[2]) }
}

/** مساطر منحنية جاهزة بنص المشهد: قوس، موجة، دائرة. */
fun WorkState.presetCurveRuler(kind: Int) {
    val s = project.summary; val w = s.width.toFloat(); val h = s.height.toFloat()
    val n = 96
    val pts = (0..n).map { i ->
        val t = i / n.toFloat()
        when (kind) {
            0 -> (w * 0.15f + w * 0.7f * t) to (h * 0.7f - h * 0.45f * kotlin.math.sin(Math.PI * t).toFloat())
            1 -> (w * 0.1f + w * 0.8f * t) to (h * 0.5f + h * 0.15f * kotlin.math.sin(Math.PI * 4 * t).toFloat())
            else -> (w / 2 + h * 0.35f * kotlin.math.cos(2 * Math.PI * t).toFloat()) to (h / 2 + h * 0.35f * kotlin.math.sin(2 * Math.PI * t).toFloat())
        }
    }
    curveRuler = FloatArray(pts.size * 2).also { o -> pts.forEachIndexed { i, p -> o[2 * i] = p.first; o[2 * i + 1] = p.second } }
    rulerCapture = false
    touch()
}
