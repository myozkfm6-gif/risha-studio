package com.risha.studio.workspace

import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.*

/**
 * محرك الفرش: كل فرشاة إعدادات حقيقية تتطبق على نقاط الخط قبل ما يتحفظ بالنواة.
 * - الخطية: ضغط، تدبيب البداية والنهاية، منحنى الضغط، رعشة، قلم مائل (خط عربي).
 * - المتعددة: خطوط متوازية (فرشاة جافة، تظليل، خط مزدوج، شعر).
 * - المتناثرة: نقاط/أشكال صغيرة مملوءة على طول المسار (بخاخ، تنقيط، عشب، نجوم، أوراق، فقاعات).
 * - الطبقية: خط عريض شفاف + خط رفيع (توهج، نيون، ظل).
 * النتيجة خطوط عادية بالنواة، تنربط بالعظام وتتحرك وتتصدّر مثل أي رسم.
 */
enum class BrushMode { Line, Multi, Scatter, Glow }

data class BrushPreset(
    val id: String,
    val name: String,
    val family: String,
    val base: BrushKind = BrushKind.Pen,
    val mode: BrushMode = BrushMode.Line,
    val size: Float = 6f,
    val opacity: Float = 1f,
    /** نسبة طول التدبيب من البداية والنهاية (0..0.5). */
    val taperIn: Float = 0f,
    val taperOut: Float = 0f,
    /** أس منحنى الضغط: <1 يزيد الحساسية، >1 يقللها، 0 = يتجاهل الضغط. */
    val gamma: Float = 1f,
    /** رعشة الموقع كنسبة من الحجم. */
    val jitter: Float = 0f,
    /** زاوية القلم المائل بالدرجات (NaN = بدون). */
    val nib: Float = Float.NaN,
    /** عدد الخطوط (متعددة) والمسافة بينها كنسبة من الحجم. */
    val lines: Int = 1,
    val gap: Float = 0.6f,
    /** المتناثرة: شكل (dot, star, blade, leaf, ring, square, heart)، الكثافة لكل حجم، مدى الانتشار، مدى حجم القطعة. */
    val shape: String = "dot",
    val density: Float = 1f,
    val spread: Float = 1f,
    val piece: Float = 0.25f,
    val stabilizer: Float = 0.35f,
)

object Brushes {
    val all: List<BrushPreset> by lazy { build() }
    val families: List<String> by lazy { all.map { it.family }.distinct() }
    fun byId(id: String) = all.firstOrNull { it.id == id }

    private val sizesAr = listOf(2f to "رفيع جداً", 4f to "رفيع", 8f to "وسط", 14f to "عريض", 24f to "عريض جداً")

    private fun build(): List<BrushPreset> {
        val out = ArrayList<BrushPreset>()
        fun add(p: BrushPreset) { out += p }
        // ١ حبر: تدبيب متنوع × أحجام
        listOf(Triple(0f, 0f, "ثابت"), Triple(0.15f, 0.25f, "مدبب"), Triple(0.3f, 0.45f, "مدبب جداً"), Triple(0f, 0.4f, "ذيل")).forEachIndexed { ti, (a, b, tn) ->
            sizesAr.forEach { (s, sn) -> add(BrushPreset("ink_${ti}_${s.toInt()}", "حبر $tn · $sn", "حبر", BrushKind.Ink, size = s, taperIn = a, taperOut = b, gamma = 0.8f)) }
        }
        // حبر سومي: تدبيب قوي ورجفة خفيفة مثل الفرشاة الصينية
        sizesAr.forEach { (s, sn) -> add(BrushPreset("sumi_${s.toInt()}", "حبر سومي · $sn", "حبر", BrushKind.Ink, size = s * 1.4f, taperIn = 0.25f, taperOut = 0.6f, gamma = 1.5f, jitter = 0.06f, stabilizer = 0.3f)) }
        // ٢ قلم تقني
        sizesAr.forEach { (s, sn) -> add(BrushPreset("pen_${s.toInt()}", "قلم تقني · $sn", "أقلام", BrushKind.Pen, size = s, gamma = 0f, stabilizer = 0.5f)) }
        sizesAr.forEach { (s, sn) -> add(BrushPreset("pen_p_${s.toInt()}", "قلم بالضغط · $sn", "أقلام", BrushKind.Pen, size = s, gamma = 1.2f)) }
        sizesAr.forEach { (s, sn) -> add(BrushPreset("pen_smooth_${s.toInt()}", "قلم ناعم مثبّت · $sn", "أقلام", BrushKind.Pen, size = s, gamma = 0.9f, taperIn = 0.08f, taperOut = 0.12f, stabilizer = 0.85f)) }
        sizesAr.take(4).forEach { (s, sn) -> add(BrushPreset("ball_${s.toInt()}", "قلم جاف · $sn", "أقلام", BrushKind.Pen, size = s * 0.6f, opacity = 0.85f, gamma = 0.4f, jitter = 0.03f, stabilizer = 0.4f)) }
        // ٣ رصاص
        listOf("HB" to 0.55f, "2B" to 0.7f, "4B" to 0.82f, "6B" to 0.95f, "H" to 0.4f).forEach { (n, o) ->
            listOf(2f to "رفيع", 4f to "وسط", 7f to "عريض").forEach { (s, sn) ->
                add(BrushPreset("pencil_${n}_${s.toInt()}", "رصاص $n · $sn", "رصاص", BrushKind.Pencil, size = s, opacity = o, gamma = 1.4f, jitter = 0.08f, stabilizer = 0.2f))
            }
        }
        // ٤ ماركر وتلوين
        listOf(1f to "معتم", 0.6f to "شفاف", 0.35f to "مائي").forEach { (o, on) ->
            sizesAr.forEach { (s, sn) -> add(BrushPreset("marker_${(o * 100).toInt()}_${s.toInt()}", "ماركر $on · $sn", "ماركر وتلوين", BrushKind.Marker, size = s * 1.5f, opacity = o, gamma = 0f)) }
        }
        // ٥ خط عربي (قلم مائل): زوايا × أحجام
        listOf(30f to "ثلث", 45f to "نسخ", 60f to "رقعة", 90f to "ديواني").forEach { (ang, n) ->
            listOf(6f to "صغير", 12f to "وسط", 20f to "كبير", 32f to "عريض").forEach { (s, sn) ->
                add(BrushPreset("callig_${ang.toInt()}_${s.toInt()}", "خط عربي ($n) · $sn", "خط عربي", BrushKind.Ink, size = s, nib = ang, gamma = 0f, taperOut = 0.08f, stabilizer = 0.5f))
            }
        }
        // ٦ فرشاة جافة / شعر / تظليل / مزدوج
        listOf(3 to "٣ شعرات", 5 to "٥ شعرات", 8 to "٨ شعرات").forEach { (n, nn) ->
            listOf(8f to "وسط", 16f to "عريض", 28f to "عريض جداً").forEach { (s, sn) ->
                add(BrushPreset("dry_${n}_${s.toInt()}", "فرشاة جافة $nn · $sn", "فرش جافة وشعر", BrushKind.Pencil, BrushMode.Multi, size = s, opacity = 0.75f, lines = n, gap = 0.9f, jitter = 0.25f, taperOut = 0.3f))
            }
        }
        listOf(2f to "رفيع", 4f to "وسط").forEach { (s, sn) ->
            listOf(4, 6, 10).forEach { n -> add(BrushPreset("hair_${n}_${s.toInt()}", "خصلات شعر ($n) · $sn", "فرش جافة وشعر", BrushKind.Ink, BrushMode.Multi, size = s, lines = n, gap = 1.6f, jitter = 0.4f, taperIn = 0.2f, taperOut = 0.5f)) }
        }
        listOf(4 to "خفيف", 7 to "متوسط", 11 to "كثيف").forEach { (n, nn) ->
            listOf(2f to "رفيع", 3f to "وسط").forEach { (s, sn) -> add(BrushPreset("hatch_${n}_${s.toInt()}", "تظليل $nn · $sn", "تظليل", BrushKind.Pencil, BrushMode.Multi, size = s, opacity = 0.7f, lines = n, gap = 3f, jitter = 0.05f)) }
        }
        listOf(3f to "رفيع", 6f to "وسط", 10f to "عريض").forEach { (s, sn) ->
            add(BrushPreset("double_${s.toInt()}", "خط مزدوج · $sn", "تظليل", BrushKind.Pen, BrushMode.Multi, size = s, lines = 2, gap = 2.5f, gamma = 0f))
            add(BrushPreset("rail_${s.toInt()}", "خط ثلاثي · $sn", "تظليل", BrushKind.Pen, BrushMode.Multi, size = s, lines = 3, gap = 2.2f, gamma = 0f))
        }
        // ٧ متناثرة
        data class Sc(val key: String, val name: String, val shape: String, val dens: Float, val spread: Float, val piece: Float, val op: Float)
        listOf(
            Sc("spray", "بخاخ", "dot", 3f, 1.6f, 0.08f, 0.6f), Sc("stipple", "تنقيط", "dot", 0.8f, 0.9f, 0.18f, 1f),
            Sc("grass", "عشب", "blade", 1.2f, 0.8f, 0.9f, 1f), Sc("stars", "نجوم", "star", 0.35f, 1.4f, 0.45f, 1f),
            Sc("leaves", "أوراق", "leaf", 0.4f, 1.3f, 0.6f, 1f), Sc("bubbles", "فقاعات", "ring", 0.4f, 1.5f, 0.4f, 0.9f),
            Sc("pixels", "مربعات", "square", 0.8f, 1.2f, 0.25f, 1f), Sc("hearts", "قلوب", "heart", 0.3f, 1.3f, 0.5f, 1f),
            Sc("snowy", "ثلج", "dot", 0.9f, 2f, 0.15f, 0.9f), Sc("sparkle", "لمعة", "star", 0.6f, 0.9f, 0.25f, 1f),
            Sc("pebbles", "حصى", "ring", 0.7f, 0.8f, 0.3f, 1f), Sc("petals", "بتلات", "leaf", 0.6f, 1.6f, 0.35f, 0.9f),
            Sc("sparks", "شرر", "blade", 0.9f, 1.8f, 0.3f, 1f),
        ).forEach { sc ->
            listOf(10f to "صغير", 20f to "وسط", 40f to "كبير").forEach { (s, sn) ->
                add(BrushPreset("sc_${sc.key}_${s.toInt()}", "${sc.name} · $sn", "متناثرة", BrushKind.Marker, BrushMode.Scatter, size = s, opacity = sc.op,
                    shape = sc.shape, density = sc.dens, spread = sc.spread, piece = sc.piece, stabilizer = 0.1f))
            }
        }
        // ٨ توهج ونيون وظل
        listOf(4f to "رفيع", 8f to "وسط", 14f to "عريض").forEach { (s, sn) ->
            add(BrushPreset("glow_${s.toInt()}", "توهج · $sn", "توهج وظلال", BrushKind.Marker, BrushMode.Glow, size = s, gamma = 0f, gap = 3.5f, opacity = 0.35f))
            add(BrushPreset("neon_${s.toInt()}", "نيون · $sn", "توهج وظلال", BrushKind.Pen, BrushMode.Glow, size = s, gamma = 0f, gap = 2.2f, opacity = 0.5f))
            add(BrushPreset("shadow_${s.toInt()}", "ظل ناعم · $sn", "توهج وظلال", BrushKind.Marker, size = s * 3f, opacity = 0.18f, gamma = 0f, taperIn = 0.2f, taperOut = 0.2f))
            add(BrushPreset("light_${s.toInt()}", "إضاءة حافة · $sn", "توهج وظلال", BrushKind.Ink, size = s, opacity = 0.6f, taperIn = 0.4f, taperOut = 0.45f))
        }
        // ٩ ألوان مائية: طبقات شفافة متراكبة بحواف غير منتظمة
        listOf(Triple(0.22f, 2, "غسلة خفيفة"), Triple(0.3f, 3, "مائي"), Triple(0.4f, 4, "مائي كثيف")).forEach { (o, n, on) ->
            sizesAr.forEach { (s, sn) -> add(BrushPreset("water_${n}_${s.toInt()}", "$on · $sn", "ألوان مائية", BrushKind.Marker, BrushMode.Multi, size = s * 2f, opacity = o, lines = n, gap = 0.35f, jitter = 0.18f, taperIn = 0.15f, taperOut = 0.25f, gamma = 0.5f)) }
        }
        // ١٠ طباشير وفحم: خطوط متعددة خشنة
        listOf(Triple(0.8f, 3, "طباشير"), Triple(0.9f, 4, "فحم")).forEach { (o, n, on) ->
            sizesAr.forEach { (s, sn) -> add(BrushPreset("chalk_${n}_${s.toInt()}", "$on · $sn", "طباشير وفحم", BrushKind.Pencil, BrushMode.Multi, size = s * 1.2f, opacity = o, lines = n, gap = 0.5f, jitter = 0.3f, gamma = 1.2f, stabilizer = 0.15f)) }
        }
        // ١١ رعشة وتأثيرات
        listOf(0.2f to "رجفة خفيفة", 0.5f to "رجفة", 1f to "خربشة").forEach { (j, jn) ->
            sizesAr.take(4).forEach { (s, sn) -> add(BrushPreset("jit_${(j * 10).toInt()}_${s.toInt()}", "$jn · $sn", "خربشة وتأثيرات", BrushKind.Pencil, size = s, jitter = j, stabilizer = 0f)) }
        }
        // ١٢ فرش بملمس حقيقي (حبيبات الورق تبين بالخط، بالمعاينة وبالتصدير)
        listOf(Triple(BrushKind.Chalk, "طباشير", 0.85f), Triple(BrushKind.Charcoal, "فحم", 0.9f), Triple(BrushKind.Watercolor, "ألوان مائية", 0.7f),
            Triple(BrushKind.Spray, "بخاخ", 0.9f), Triple(BrushKind.Crayon, "ألوان شمع", 1f)).forEach { (k, n, o) ->
            sizesAr.forEach { (s, sn) -> add(BrushPreset("tex_${k.id}_${s.toInt()}", "$n · $sn", "فرش بملمس", k, size = s * if (k == BrushKind.Spray || k == BrushKind.Watercolor) 2.5f else 1.4f, opacity = o, gamma = 0.9f, stabilizer = 0.3f)) }
        }
        return out
    }

    // ───────── تطبيق الفرشاة ─────────

    /** يحوّل نقاط المستخدم [x,y,p] إلى خطوط جاهزة للنواة. */
    fun strokes(b: BrushPreset, pts: List<List<Float>>, color: Int, sizeMul: Float, opacityMul: Float, seed: Int): List<JSONObject> {
        if (pts.size < 2) return emptyList()
        val rnd = java.util.Random(seed.toLong())
        val size = b.size * sizeMul
        val op = (b.opacity * opacityMul).coerceIn(0.02f, 1f)
        val col = color.toLong() and 0xFFFFFFFFL
        // طول تراكمي لحساب التدبيب
        val acc = FloatArray(pts.size)
        for (i in 1 until pts.size) acc[i] = acc[i - 1] + hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1])
        val total = acc.last().coerceAtLeast(1e-3f)
        fun press(i: Int): Float {
            var p = if (b.gamma == 0f) 1f else pts[i][2].coerceIn(0.05f, 1f).pow(b.gamma)
            if (!b.nib.isNaN()) {
                val j = if (i + 1 < pts.size) i + 1 else i
                val k = if (j == i) i - 1 else i
                val a = atan2(pts[j][1] - pts[k][1], pts[j][0] - pts[k][0])
                p *= 0.18f + 0.82f * abs(sin(a - Math.toRadians(b.nib.toDouble()).toFloat()))
            }
            val t = acc[i] / total
            if (b.taperIn > 0f && t < b.taperIn) p *= (t / b.taperIn).coerceIn(0.05f, 1f)
            if (b.taperOut > 0f && t > 1f - b.taperOut) p *= ((1f - t) / b.taperOut).coerceIn(0.05f, 1f)
            return p.coerceIn(0.05f, 1f)
        }
        fun line(points: List<FloatArray>, w: Float, o: Float, brush: BrushKind = b.base) = JSONObject().put("id", 0).put("color", col).put("width", w.toDouble())
            .put("brush", brush.id).put("opacity", o.toDouble()).put("closed", false).put("fill", JSONObject.NULL)
            .put("points", JSONArray(points.map { JSONObject().put("x", it[0].toDouble()).put("y", it[1].toDouble()).put("p", it[2].toDouble()) }))
        fun normal(i: Int): Pair<Float, Float> {
            val j = (i + 1).coerceAtMost(pts.size - 1); val k = (i - 1).coerceAtLeast(0)
            val dx = pts[j][0] - pts[k][0]; val dy = pts[j][1] - pts[k][1]; val l = hypot(dx, dy).coerceAtLeast(1e-4f)
            return -dy / l to dx / l
        }
        return when (b.mode) {
            BrushMode.Line -> listOf(line(pts.indices.map { i ->
                val jx = if (b.jitter > 0) (rnd.nextFloat() - 0.5f) * size * b.jitter else 0f
                val jy = if (b.jitter > 0) (rnd.nextFloat() - 0.5f) * size * b.jitter else 0f
                floatArrayOf(pts[i][0] + jx, pts[i][1] + jy, press(i))
            }, size, op))
            BrushMode.Multi -> (0 until b.lines).map { k ->
                val off = (k - (b.lines - 1) / 2f) * size * b.gap / b.lines * 2f
                val drift = (rnd.nextFloat() - 0.5f) * size * b.jitter
                val len = 1f - rnd.nextFloat() * b.jitter * 0.5f
                val n = max(2, (pts.size * len).toInt())
                line((0 until n).map { i ->
                    val (nx, ny) = normal(i)
                    floatArrayOf(pts[i][0] + nx * (off + drift), pts[i][1] + ny * (off + drift), press(i))
                }, max(0.6f, size / b.lines.coerceAtLeast(1) * 1.2f), op)
            }
            BrushMode.Glow -> listOf(
                line(pts.indices.map { floatArrayOf(pts[it][0], pts[it][1], press(it)) }, size * b.gap, op, BrushKind.Marker),
                line(pts.indices.map { floatArrayOf(pts[it][0], pts[it][1], press(it)) }, size * 0.45f, 1f).put("color", 0xFFFFFFFFL and (col or 0x00F0F0F0L)),
            )
            BrushMode.Scatter -> {
                val out = ArrayList<JSONObject>()
                val step = (size / (b.density * 2f)).coerceAtLeast(1f)
                var nextAt = 0f
                for (i in 1 until pts.size) {
                    while (nextAt <= acc[i] && out.size < 1500) {
                        val t = ((nextAt - acc[i - 1]) / (acc[i] - acc[i - 1]).coerceAtLeast(1e-4f)).coerceIn(0f, 1f)
                        val x = pts[i - 1][0] + (pts[i][0] - pts[i - 1][0]) * t
                        val y = pts[i - 1][1] + (pts[i][1] - pts[i - 1][1]) * t
                        val a = rnd.nextFloat() * 6.2832f; val r = sqrt(rnd.nextFloat()) * size * b.spread * 0.5f
                        val pr = pts[i][2].coerceIn(0.2f, 1f)
                        val ps = size * b.piece * (0.6f + rnd.nextFloat() * 0.8f) * pr
                        val shp = shape(b.shape, x + cos(a) * r, y + sin(a) * r, ps, rnd.nextFloat() * 6.2832f)
                        val o2 = (op * (0.6f + rnd.nextFloat() * 0.4f)).coerceIn(0.02f, 1f)
                        if (b.shape == "ring" || b.shape == "blade") out += line(shp.map { floatArrayOf(it.first, it.second, 1f) }, max(0.8f, ps * 0.25f), o2).put("closed", b.shape == "ring")
                        else out += JSONObject().put("id", 0).put("color", col).put("width", 0.0).put("brush", "marker").put("opacity", o2.toDouble())
                            .put("closed", true).put("fill", col).put("points", JSONArray(shp.map { JSONObject().put("x", it.first.toDouble()).put("y", it.second.toDouble()).put("p", 1.0) }))
                        nextAt += step
                    }
                }
                out
            }
        }
    }

    private fun shape(kind: String, x: Float, y: Float, s: Float, rot: Float): List<Pair<Float, Float>> {
        fun rp(px: Float, py: Float) = (x + px * cos(rot) - py * sin(rot)) to (y + px * sin(rot) + py * cos(rot))
        return when (kind) {
            "star" -> (0 until 10).map { k -> val a = k / 10f * 6.2832f; val r = if (k % 2 == 0) s else s * 0.42f; rp(cos(a) * r, sin(a) * r) }
            "blade" -> listOf(x to y, (x + sin(rot) * s * 0.4f) to (y - s * 1.6f), (x + sin(rot) * s * 0.7f) to (y - s * 2.4f))
            "leaf" -> (0 until 12).map { k -> val a = k / 12f * 6.2832f; rp(cos(a) * s, sin(a) * s * 0.45f) }
            "square" -> listOf(rp(-s, -s), rp(s, -s), rp(s, s), rp(-s, s))
            "heart" -> (0 until 16).map { k -> val t = k / 16f * 6.2832f; val hx = 16 * sin(t).pow(3); val hy = -(13 * cos(t) - 5 * cos(2 * t) - 2 * cos(3 * t) - cos(4 * t)); (x + hx * s / 16f) to (y + hy * s / 16f) }
            else -> (0 until 10).map { k -> val a = k / 10f * 6.2832f; (x + cos(a) * s) to (y + sin(a) * s) }
        }
    }
}

/** استوديو الألوان: أكثر من 1000 لون مرتبة بعائلات. */
object ColorStudio {
    val families: List<Pair<String, List<Int>>> by lazy {
        val out = ArrayList<Pair<String, List<Int>>>()
        val hueNames = listOf("أحمر", "برتقالي محمر", "برتقالي", "عنبري", "أصفر", "ليموني", "أخضر فاتح", "أخضر", "زمردي", "فيروزي", "سماوي", "أزرق فاتح",
            "أزرق", "نيلي", "بنفسجي", "أرجواني", "فوشيا", "وردي", "قرمزي", "توتي", "خوخي", "زيتوني", "نعناعي", "ليلكي")
        // ٢٤ صبغة × ٤٢ (٧ إضاءات × ٦ تشبعات) = ١٠٠٨
        hueNames.forEachIndexed { i, n ->
            val h = i * 15f
            val list = ArrayList<Int>()
            for (s in listOf(1f, 0.82f, 0.64f, 0.46f, 0.3f, 0.16f)) for (v in listOf(1f, 0.9f, 0.78f, 0.64f, 0.5f, 0.36f, 0.22f)) list += android.graphics.Color.HSVToColor(floatArrayOf(h, s, v))
            out += n to list
        }
        out += "رمادي" to (0..23).map { val g = (255 * it / 23f).toInt(); android.graphics.Color.rgb(g, g, g) }
        out += "ألوان البشرة" to listOf(0xFFFFE0CC, 0xFFFDD5B1, 0xFFF5C6A5, 0xFFEBB58F, 0xFFE0A47A, 0xFFD39168, 0xFFC27E56, 0xFFB06C48, 0xFF9A5A3A, 0xFF84492F,
            0xFF6E3B26, 0xFF5A301F, 0xFF4A2618, 0xFFF3D9C4, 0xFFE8C2A0, 0xFFD9A982).map { it.toInt() }
        out += "كرتون" to listOf(0xFFFF4D6D, 0xFFFFC93C, 0xFF4CC9F0, 0xFF7BD389, 0xFFB388EB, 0xFFFF8C42, 0xFF2EC4B6, 0xFFE71D36, 0xFF011627, 0xFFFDFFFC,
            0xFFFF9F1C, 0xFF3A86FF, 0xFF8338EC, 0xFFFB5607, 0xFFFFBE0B, 0xFF06D6A0).map { it.toInt() }
        out += "باستيل" to listOf(0xFFFFD6E0, 0xFFFFEFCF, 0xFFE2F0CB, 0xFFB5EAD7, 0xFFC7CEEA, 0xFFFFDAC1, 0xFFE0BBE4, 0xFFD4F0F0, 0xFFFCE1E4, 0xFFDAEAF6,
            0xFFF6EAC2, 0xFFE8DFF5).map { it.toInt() }
        out += "ترابي" to listOf(0xFF8B5E3C, 0xFFA47148, 0xFFC19A6B, 0xFF6F4E37, 0xFF556B2F, 0xFF8F9779, 0xFFBDB76B, 0xFFCD853F, 0xFF7B3F00, 0xFF4B3621,
            0xFFD2B48C, 0xFF9C6644).map { it.toInt() }
        out += "نيون" to listOf(0xFF39FF14, 0xFFFF073A, 0xFF04D9FF, 0xFFFFF01F, 0xFFBC13FE, 0xFFFF5F1F, 0xFFFF10F0, 0xFF0FF0FC).map { it.toInt() }
        out
    }
    val count: Int get() = families.sumOf { it.second.size }

    /** ألوان متناسقة مع لون: مكمل، متجاورين، ثلاثي، فاتح، غامق. */
    fun harmony(c: Int): List<Pair<String, Int>> {
        val hsv = FloatArray(3); android.graphics.Color.colorToHSV(c, hsv)
        fun h(d: Float, s: Float = hsv[1], v: Float = hsv[2]) = android.graphics.Color.HSVToColor(floatArrayOf((hsv[0] + d + 360f) % 360f, s.coerceIn(0f, 1f), v.coerceIn(0f, 1f)))
        return listOf("مكمل" to h(180f), "مجاور ١" to h(30f), "مجاور ٢" to h(-30f), "ثلاثي ١" to h(120f), "ثلاثي ٢" to h(240f),
            "أفتح" to h(0f, hsv[1] * 0.6f, hsv[2] * 1.15f + 0.1f), "أغمق" to h(0f, hsv[1] * 1.05f, hsv[2] * 0.6f), "ظل ملون" to h(-20f, hsv[1] * 0.9f, hsv[2] * 0.55f))
    }
}
