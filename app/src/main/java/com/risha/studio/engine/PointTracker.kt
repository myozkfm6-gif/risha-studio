package com.risha.studio.engine

import kotlin.math.max
import kotlin.math.min
import kotlin.math.sqrt

/**
 * تتبّع نقطة بفيديو (مثل OpenToonz Motion Tracking):
 * نقص مربع حول النقطة من الإطار الأول، وبكل إطار نلكَى أشبه مكان بيه داخل منطقة بحث
 * بالارتباط المتقاطع المطبّع (NCC) — ما يتأثر بتغير الإضاءة. الدقة دون البكسل بتقريب قطع مكافئ.
 * القالب يتحدّث شوية بكل إطار حتى يتحمل تغير شكل الجسم، ويرجع للأصلي إذا الثقة نزلت.
 */
class PointTracker(private val patch: Int = 10, private val search: Int = 24, private val adapt: Float = 0.15f) {

    /** إطار رمادي: قيم 0..255. */
    class Gray(val w: Int, val h: Int, val px: FloatArray) {
        operator fun get(x: Int, y: Int): Float = px[y.coerceIn(0, h - 1) * w + x.coerceIn(0, w - 1)]
        companion object {
            fun fromArgb(w: Int, h: Int, argb: IntArray) = Gray(w, h, FloatArray(w * h) { i ->
                val c = argb[i]; 0.299f * ((c shr 16) and 0xFF) + 0.587f * ((c shr 8) and 0xFF) + 0.114f * (c and 0xFF)
            })
        }
    }

    data class Point(val x: Float, val y: Float, val score: Float)

    /** يرجّع مكان النقطة بكل إطار (أول نقطة = start). يقف إذا ضاعت النقطة كلش (يكرر آخر مكان). */
    fun track(frames: List<Gray>, startX: Float, startY: Float, onProgress: (Float) -> Unit = {}): List<Point> {
        if (frames.isEmpty()) return emptyList()
        val n = patch * 2 + 1
        val orig = sample(frames[0], startX, startY, n)
        var tpl = orig.copyOf()
        val out = ArrayList<Point>(frames.size)
        out += Point(startX, startY, 1f)
        var cx = startX; var cy = startY
        var vx = 0f; var vy = 0f
        for (k in 1 until frames.size) {
            val f = frames[k]
            // نتوقع المكان من السرعة السابقة حتى الحركة السريعة ما تطلع برا منطقة البحث
            val px = cx + vx; val py = cy + vy
            val best = matchAround(f, tpl, px.toInt(), py.toInt(), n)
            val nx: Float; val ny: Float
            if (best.score < 0.35f) {
                // ضاعت: نجرب بالقالب الأصلي بمنطقة أوسع
                val again = matchAround(f, orig, px.toInt(), py.toInt(), n, search * 2)
                if (again.score >= 0.35f) { nx = again.x; ny = again.y; tpl = orig.copyOf() } else { out += Point(cx, cy, again.score); onProgress(k / (frames.size - 1f)); continue }
            } else { nx = best.x; ny = best.y }
            vx = (nx - cx) * 0.7f; vy = (ny - cy) * 0.7f
            cx = nx; cy = ny
            out += Point(cx, cy, best.score)
            if (best.score > 0.6f) {
                val cur = sample(f, cx, cy, n)
                for (i in tpl.indices) tpl[i] = tpl[i] * (1 - adapt) + cur[i] * adapt
            }
            onProgress(k / (frames.size - 1f))
        }
        return out
    }

    private fun sample(f: Gray, cx: Float, cy: Float, n: Int): FloatArray {
        val r = n / 2
        val x0 = cx.toInt() - r; val y0 = cy.toInt() - r
        return FloatArray(n * n) { i -> f[x0 + i % n, y0 + i / n] }
    }

    private fun matchAround(f: Gray, tpl: FloatArray, cx: Int, cy: Int, n: Int, rad: Int = search): Point {
        val r = n / 2
        val tm = tpl.average().toFloat()
        var ts = 0f
        for (v in tpl) ts += (v - tm) * (v - tm)
        ts = sqrt(ts)
        val sw = rad * 2 + 1
        val scores = FloatArray(sw * sw) { -1f }
        var bi = -1; var bs = -2f
        for (dy in -rad..rad) for (dx in -rad..rad) {
            val x0 = cx + dx - r; val y0 = cy + dy - r
            var m = 0f
            for (j in 0 until n) for (i in 0 until n) m += f[x0 + i, y0 + j]
            m /= n * n
            var num = 0f; var den = 0f
            for (j in 0 until n) for (i in 0 until n) {
                val a = f[x0 + i, y0 + j] - m
                num += a * (tpl[j * n + i] - tm); den += a * a
            }
            val s = if (den <= 1e-3f || ts <= 1e-3f) 0f else num / (sqrt(den) * ts)
            val idx = (dy + rad) * sw + (dx + rad)
            scores[idx] = s
            if (s > bs) { bs = s; bi = idx }
        }
        val bx = bi % sw; val by = bi / sw
        // دقة دون البكسل: قطع مكافئ بكل محور
        fun sub(a: Float, b: Float, c: Float): Float { val d = a - 2 * b + c; return if (kotlin.math.abs(d) < 1e-6f) 0f else (0.5f * (a - c) / d).coerceIn(-0.5f, 0.5f) }
        val ox = if (bx in 1 until sw - 1) sub(scores[by * sw + bx - 1], bs, scores[by * sw + bx + 1]) else 0f
        val oy = if (by in 1 until sw - 1) sub(scores[(by - 1) * sw + bx], bs, scores[(by + 1) * sw + bx]) else 0f
        return Point(cx + (bx - rad) + ox, cy + (by - rad) + oy, max(-1f, min(1f, bs)))
    }
}
