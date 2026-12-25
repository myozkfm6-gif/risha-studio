package com.risha.studio.live

import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.asin
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin
import kotlin.math.tan

/**
 * كاميرا المسرح. الوحدة = طول الشخصية: يمين +x، فوك +y، والجمهور بجهة +z.
 * تباوع على نقطة من بُعد [dist]. المدار يلف حول النقطة، والطيران يلف حول العين نفسها.
 */
data class Cam(val tx: Float = 0f, val ty: Float = 0.5f, val tz: Float = 0f, val yaw: Float = 0f, val pitch: Float = 0.14f, val dist: Float = 4f) {
    private val cy get() = cos(yaw); private val sy get() = sin(yaw); private val cp get() = cos(pitch); private val sp get() = sin(pitch)
    /** اتجاه النظر. */
    val fx get() = -sy * cp; val fy get() = -sp; val fz get() = -cy * cp
    /** يمين الصورة. */
    val rx get() = cy; val rz get() = -sy
    /** فوك الصورة. */
    val ux get() = -sy * sp; val uy get() = cp; val uz get() = -cy * sp
    val ex get() = tx - fx * dist; val ey get() = ty - fy * dist; val ez get() = tz - fz * dist

    /** ما نخلي العين تنزل جوه الأرض، ولا الأرقام تطلع عن المعقول. */
    fun safe(fly: Boolean): Cam {
        fun ok(v: Float, d: Float, lo: Float, hi: Float) = if (v.isFinite()) v.coerceIn(lo, hi) else d
        val d = ok(dist, 4f, MIN_DIST, MAX_DIST)
        var c = Cam(ok(tx, 0f, -FAR, FAR), ok(ty, 0.5f, 0f, 60f), ok(tz, 0f, -FAR, FAR), ok(yaw, 0f, -1e4f, 1e4f), ok(pitch, 0.14f, if (fly) -1.4f else -0.6f, TOP), d)
        if (c.ey < EYE_LOW) c = if (fly) c.copy(ty = min(60f, c.ty + EYE_LOW - c.ey)) else c.copy(pitch = asin(((EYE_LOW - c.ty) / d).coerceIn(-1f, 1f)))
        return c
    }

    /** سحب إصبع: مدار حول المجموعة، أو لفّة الراس بالطيران (العين تبقى بمكانها). */
    fun drag(dx: Float, dy: Float, fly: Boolean): Cam {
        if (!fly) return copy(yaw = yaw - dx * TURN, pitch = pitch + dy * TURN).safe(false)
        val n = copy(yaw = yaw + dx * TURN * 0.6f, pitch = (pitch - dy * TURN * 0.6f).coerceIn(-1.4f, TOP))
        return n.copy(tx = ex + n.fx * dist, ty = ey + n.fy * dist, tz = ez + n.fz * dist).safe(true)
    }

    /** تكبير [k] مرة: بالمدار نقترب من المجموعة، وبالطيران نمشي لگدام. */
    fun zoom(k: Float, fly: Boolean): Cam {
        if (!k.isFinite() || k <= 0f) return this
        return if (fly) walk((k - 1f) * dist, 0f) else copy(dist = dist / k).safe(false)
    }

    /** إصبعين يسحبون: المشهد يمشي ويا الأصابع. [focal] بكسل. */
    fun pan(dx: Float, dy: Float, focal: Float): Cam {
        val k = dist / focal
        return copy(tx = tx - (rx * dx - ux * dy) * k, ty = ty + uy * dy * k, tz = tz - (rz * dx - uz * dy) * k).safe(false)
    }

    /** مشي بالطيران: لگدام وعلى الجنب. */
    fun walk(ahead: Float, side: Float): Cam = copy(tx = tx + fx * ahead + rx * side, ty = max(0f, ty + fy * ahead), tz = tz + fz * ahead + rz * side).safe(true)

    /** خطوة ناعمة باتجاه [to]. */
    fun toward(to: Cam, k: Float): Cam {
        fun l(a: Float, b: Float) = a + (b - a) * k
        return Cam(l(tx, to.tx), l(ty, to.ty), l(tz, to.tz), l(yaw, to.yaw), l(pitch, to.pitch), l(dist, to.dist))
    }
    fun near(o: Cam) = abs(tx - o.tx) + abs(ty - o.ty) + abs(tz - o.tz) < 1e-3f && abs(yaw - o.yaw) + abs(pitch - o.pitch) < 1e-3f && abs(dist - o.dist) < 1e-3f

    /** نفس اللقطة بأقرب لفّة من [from] (حتى الانتقال ما يفتر دورات زايدة). */
    fun nearTurn(from: Cam): Cam { val full = (2 * PI).toFloat(); return copy(yaw = yaw + Math.round((from.yaw - yaw) / full) * full) }

    fun toJson(): JSONArray = JSONArray(listOf(tx, ty, tz, yaw, pitch, dist).map { it.toDouble() })

    companion object {
        const val MIN_DIST = 0.4f; const val MAX_DIST = 80f; const val FAR = 400f; const val EYE_LOW = 0.05f; const val TURN = 0.0062f
        const val TOP = 1.535f // 88 درجة
        val FOV_TAN = tan(0.36f) // فتحة 41 درجة
        fun of(a: JSONArray?): Cam? = if (a == null || a.length() < 6) null else FloatArray(6) { a.optDouble(it, Double.NaN).toFloat() }.let { v -> if (v.all { it.isFinite() }) Cam(v[0], v[1], v[2], v[3], v[4], v[5]) else null }
    }
}

/** إسقاط على شاشة [w]×[h]. */
class Lens(val cam: Cam, val w: Float, val h: Float) {
    val focal = min(h, w) / 2f / Cam.FOV_TAN
    private val ex = cam.ex; private val ey = cam.ey; private val ez = cam.ez
    private val fx = cam.fx; private val fy = cam.fy; private val fz = cam.fz
    private val rx = cam.rx; private val rz = cam.rz
    private val ux = cam.ux; private val uy = cam.uy; private val uz = cam.uz

    /** (يمين، فوك، عمق) بالنسبة للكاميرا. */
    fun view(x: Float, y: Float, z: Float, o: FloatArray, i: Int = 0) {
        val dx = x - ex; val dy = y - ey; val dz = z - ez
        o[i] = dx * rx + dz * rz; o[i + 1] = dx * ux + dy * uy + dz * uz; o[i + 2] = dx * fx + dy * fy + dz * fz
    }
    fun sx(v: FloatArray, i: Int = 0) = w / 2f + v[i] / v[i + 2] * focal
    fun sy(v: FloatArray, i: Int = 0) = h / 2f - v[i + 1] / v[i + 2] * focal

    /** نقطة على الشاشة، أو null إذا ورا الكاميرا. */
    fun point(x: Float, y: Float, z: Float): FloatArray? { val v = FloatArray(3); view(x, y, z, v); return if (v[2] < NEAR) null else floatArrayOf(sx(v), sy(v), v[2]) }

    companion object { const val NEAR = 0.04f }
}

/** إعدادات المسرح. تنحفظ ويا المشروع. */
data class StageSetup(
    val count: Int = 1,
    /** كم شخصية بكل صف (الافتراضي ست بصف واحد). */
    val perRow: Int = 6,
    /** المسافة بين وحدة ووحدة، وبين صف وصف (بعرض الشخصية). */
    val gap: Float = 1.25f, val rowGap: Float = 1.6f,
    /** اتجاه الصف بالدرجات: 0 يمين ويسار، 90 وحدة ورا الثانية. */
    val angle: Float = 0f,
    /** وسط المجموعة على الأرض. */
    val cx: Float = 0f, val cz: Float = 0f,
    /** النسخ تباوع على الكاميرا (وإلا ألواح ثابتة بمكانها). */
    val facing: Boolean = true,
    val grid: Boolean = true, val shadow: Boolean = true, val floor: Int = 0,
    val bones: Boolean = true, val fly: Boolean = false, val split: Float = 0.5f,
    val cam: Cam? = null, val views: List<Pair<String, Cam>> = emptyList(),
) {
    /** أماكن الشخصيات (x، z): الصف الأول گدام، والباقي وراه، وكل صف متوسّط. [width] عرض الشخصية. */
    fun slots(width: Float): List<FloatArray> {
        val n = max(1, count); val per = max(1, perRow)
        val a = Math.toRadians(angle.toDouble()); val ca = cos(a).toFloat(); val sa = sin(a).toFloat()
        val dx = gap * width; val dz = rowGap * width
        val rows = (n + per - 1) / per
        return List(n) { i ->
            val row = i / per; val inRow = min(per, n - row * per)
            val along = (i % per - (inRow - 1) / 2f) * dx; val back = (row - (rows - 1) / 2f) * dz
            // الصفوف تروح لورا (‎-z)
            floatArrayOf(cx + along * ca - back * sa, cz - along * sa - back * ca)
        }
    }

    /** كاميرا تبيّن كل المجموعة. */
    fun home(width: Float, aspect: Float): Cam = look(0f, 0.16f, width, aspect)
    fun look(yaw: Float, pitch: Float, width: Float, aspect: Float): Cam {
        val s = slots(width); val c = cos(yaw); val k = sin(yaw)
        // عرض المجموعة وعمقها من هالزاوية
        val across = s.maxOf { abs((it[0] - cx) * c - (it[1] - cz) * k) } + width * 0.6f
        val deep = s.maxOf { abs((it[0] - cx) * k + (it[1] - cz) * c) }
        val up = sin(max(0f, pitch))
        val tall = max(0.62f, deep * sin(abs(pitch)) + 0.62f * cos(pitch) + 0.75f * up)
        val hx = Cam.FOV_TAN * (if (aspect >= 1f) aspect else 1f); val hy = Cam.FOV_TAN * (if (aspect >= 1f) 1f else 1f / aspect)
        return Cam(cx, 0.5f * cos(pitch), cz, yaw, pitch, max(across / hx, tall / hy) * 1.08f + deep * cos(pitch) + 0.75f * up).safe(false)
    }

    fun toJson(): JSONObject = JSONObject().put("count", count).put("per", perRow).put("gap", gap.toDouble()).put("rowGap", rowGap.toDouble()).put("angle", angle.toDouble())
        .put("cx", cx.toDouble()).put("cz", cz.toDouble()).put("facing", facing).put("grid", grid).put("shadow", shadow).put("floor", floor).put("bones", bones).put("fly", fly).put("split", split.toDouble())
        .put("cam", cam?.toJson() ?: JSONObject.NULL).put("views", JSONArray(views.map { JSONObject().put("name", it.first).put("cam", it.second.toJson()) }))

    companion object {
        val GAP = 0.6f..4f; val ROW = 0.6f..6f; val MOVE = -6f..6f
        fun of(text: String?): StageSetup = runCatching {
            val o = JSONObject(text!!); val d = StageSetup()
            fun f(k: String, v: Float, r: ClosedFloatingPointRange<Float>) = o.optDouble(k, v.toDouble()).toFloat().let { if (it.isFinite()) it.coerceIn(r) else v }
            StageSetup(o.optInt("count", 1).coerceIn(1, 5000), o.optInt("per", 6).coerceIn(1, 60), f("gap", d.gap, GAP), f("rowGap", d.rowGap, ROW), f("angle", 0f, -180f..180f),
                f("cx", 0f, MOVE), f("cz", 0f, MOVE), o.optBoolean("facing", true), o.optBoolean("grid", true), o.optBoolean("shadow", true), o.optInt("floor", 0), o.optBoolean("bones", true), o.optBoolean("fly", false), f("split", 0.5f, 0.2f..0.8f),
                Cam.of(o.optJSONArray("cam")), o.optJSONArray("views")?.let { a -> (0 until a.length()).mapNotNull { i -> a.optJSONObject(i)?.let { v -> Cam.of(v.optJSONArray("cam"))?.let { c -> v.optString("name", "${i + 1}") to c } } } } ?: emptyList())
        }.getOrDefault(StageSetup())
    }
}

/** لوح الشخصية بالفراغ: من بكسلات المشروع لزوايا بالمسرح. */
class Body(val ax: Float, val floorY: Float, val height: Float, val width: Float) {
    /** عرض الشخصية بوحدة المسرح (الطول = 1). */
    val wide get() = (width / height).coerceIn(0.15f, 3f)

    /** زوايا الجزء [x0,y0,x1,y1] من المشروع بمكان [slot]: (يسار فوك، يمين فوك، يمين جوه، يسار جوه)، كل زاوية (يمين، فوك، عمق). */
    fun quad(l: Lens, slot: FloatArray, r: FloatArray, facing: Boolean, out: FloatArray, shadow: Boolean = false) {
        val c = l.cam
        var ax0 = 1f; var az = 0f; var upX = 0f; var upY = 1f; var upZ = 0f
        if (facing) {
            // من ورا نشوف ظهر اللوح: اليمين يصير يسار مثل الحقيقة
            val s = if (cos(c.yaw) < 0f) -1f else 1f
            ax0 = c.rx * s; az = c.rz * s
            // من فوك: اللوح يميل حتى الشخصية تبقى تنشاف بدل ما تصير خط
            val t = max(0f, c.pitch - 0.6f) * 0.85f
            upY = cos(t); upX = -sin(c.yaw) * sin(t); upZ = -cos(c.yaw) * sin(t)
        }
        if (shadow) { upX = 0.38f; upY = 0f; upZ = -0.42f }
        for (k in 0..3) {
            val dx = (if (k == 1 || k == 2) r[2] else r[0]); val dy = if (k >= 2) r[3] else r[1]
            val x = (dx - ax) / height; val y = (floorY - dy) / height
            l.view(slot[0] + ax0 * x + upX * y, if (shadow) 0.002f else upY * y, slot[1] + az * x + upZ * y, out, k * 3)
        }
    }
}

/** يقص مضلع (نقاط كاميرا) على المستوى القريب. */
fun clipNear(p: List<FloatArray>, near: Float = Lens.NEAR): List<FloatArray> {
    val out = ArrayList<FloatArray>()
    for (i in p.indices) {
        val a = p[i]; val b = p[(i + 1) % p.size]
        if (a[2] >= near) out += a
        if ((a[2] >= near) != (b[2] >= near)) { val t = (near - a[2]) / (b[2] - a[2]); out += floatArrayOf(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, near) }
    }
    return out
}
