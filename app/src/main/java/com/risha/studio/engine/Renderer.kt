package com.risha.studio.engine

import android.graphics.Bitmap
import kotlin.math.roundToInt
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PorterDuff
import android.graphics.PorterDuffXfermode
import android.graphics.Rect
import android.graphics.RectF

/**
 * ذاكرة الأشكال: الشكل الي ما تغيّر (خلفية، جسم واقف، تكبير وتحريك العرض، إعادة التشغيل) يرجع بنفس كائن المسار،
 * فلا ينبني من جديد ولا كرت الشاشة يعيد تقطيعه. الشكل الي يتغير كل إطار يستعمل مسار واحد مؤقت بلا أي حجز.
 * المفتاح بصمة 64 بت لكل النقاط + عددها، فالصورة نفسها بالضبط.
 */
class ShapeCache(private val maxPoints: Int = Mem.shapePoints) {
    private class Kept(val path: Path, val n: Int)
    private val kept = object : LinkedHashMap<Long, Kept>(256, 0.75f, true) {}
    private val seen = LongArray(8192)
    private val scratch = Path()
    private var points = 0
    var hits = 0L; private set
    var builds = 0L; private set

    private fun build(p: Path, l: FloatArray, at: Int, n: Int): Path {
        builds++
        p.rewind()
        if (n > 0) {
            var k = at
            p.moveTo(l[k], l[k + 1]); k += 2
            for (q in 1 until n) { p.lineTo(l[k], l[k + 1]); k += 2 }
            p.close()
        }
        p.fillType = Path.FillType.WINDING
        return p
    }

    fun get(l: FloatArray, at: Int, n: Int): Path {
        if (n < 3 || !on) return build(scratch, l, at, n)
        var h = -0x61c8864680b583ebL * n
        for (k in at until at + n * 2) { h = (h xor l[k].toRawBits().toLong()) * -0x4b47d0c55f0b6d4bL; h = h xor (h ushr 29) }
        val c = kept[h]
        if (c != null && c.n == n) { hits++; return c.path }
        // أول مرة نشوفه: يجوز شكل يتحرك وما يرجع. ثاني مرة نحتفظ بيه
        val slot = (h ushr 40).toInt() and (seen.size - 1)
        if (seen[slot] != h || n > maxPoints / 4) { seen[slot] = h; return build(scratch, l, at, n) }
        val p = build(Path(), l, at, n)
        kept.put(h, Kept(p, n))?.let { points -= it.n }
        points += n
        val it = kept.entries.iterator()
        while (points > maxPoints && it.hasNext()) { points -= it.next().value.n; it.remove() }
        return p
    }

    fun clear() { kept.clear(); points = 0 }

    /** تنطفي وقت القياس حتى نعرف فائدتها الحقيقية على الجهاز. */
    companion object { @Volatile var on = true }
}

/**
 * يرسم قائمة الرسم التي تحسبها النواة على Canvas أندرويد. نفس الدالة للمعاينة (Canvas مسرَّع بالـGPU من النظام)
 * وللتصدير (Canvas على Bitmap) حتى تتطابق النتيجة.
 */
class Renderer {
    private val patCache = HashMap<Long, Bitmap>()

    /** نقش متكرر: خلية 32 بكسل نرسمها بنفس معادلة المحرك، وتنمط وتدور حسب (a→b) = اتجاه وحجم الخلية. */
    private fun patternShader(kind: Int, c1: Int, c2: Int, ax: Float, ay: Float, bx: Float, by: Float): android.graphics.Shader {
        val n = 32
        val key = (kind.toLong() shl 56) xor (c1.toLong() and 0xFFFFFFFFL shl 24) xor (c2.toLong() and 0xFFFFFFFFL)
        val tile = patCache.getOrPut(key) {
            if (patCache.size > 32) patCache.clear()
            val px = IntArray(n * n)
            for (y in 0 until n) for (x in 0 until n) {
                // خلية 2×2 حتى الشطرنج يتكرر صح
                val u = (x + 0.5f) / n * 2f; val v = (y + 0.5f) / n * 2f
                val fu = u - kotlin.math.floor(u); val fv = v - kotlin.math.floor(v)
                val hit = when (kind) {
                    1 -> fu < 0.5f
                    2 -> (fu - 0.5f) * (fu - 0.5f) + (fv - 0.5f) * (fv - 0.5f) < 0.09f
                    3 -> ((kotlin.math.floor(u) + kotlin.math.floor(v)).toInt() and 1) == 1
                    else -> kotlin.math.abs(fu - 0.5f) < 0.12f || kotlin.math.abs(fv - 0.5f) < 0.12f
                }
                px[y * n + x] = if (hit) c2 else c1
            }
            Bitmap.createBitmap(px, n, n, Bitmap.Config.ARGB_8888)
        }
        val dx = bx - ax; val dy = by - ay
        val cell = kotlin.math.hypot(dx, dy).coerceAtLeast(1f)
        val m = Matrix().apply { setScale(cell * 2f / n, cell * 2f / n); postRotate(Math.toDegrees(kotlin.math.atan2(dy, dx).toDouble()).toFloat()); postTranslate(ax, ay) }
        return android.graphics.BitmapShader(tile, android.graphics.Shader.TileMode.REPEAT, android.graphics.Shader.TileMode.REPEAT).apply { setLocalMatrix(m) }
    }

    private val meshCache = HashMap<String, Bitmap>()
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
    private val img = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    private val layerPaint = Paint()
    private val path = Path()
    private val seen = Rect()
    private val fxKept = LinkedHashMap<Long, Bitmap>()
    private val fxSeen = HashSet<Long>()
    private companion object { const val BIG = 100_000_000; val FX_KEEP = if (Runtime.getRuntime().maxMemory() > 200L shl 20) 2 else 1 }
    private fun skip(l: FloatArray, i: Int) = i + when (l[i].toInt()) { 2 -> 4; 3 -> { var k = i + 4; repeat(l[i + 3].toInt()) { k += 1 + l[k].toInt() * 2 }; k - i }; else -> l.size }
    /** المؤثرات جاية مباشرة ورا رأس الطبقة (بدون قناع قبلها ممكن يقصها). */
    private fun fxFirst(l: FloatArray, start: Int, at: Int) = start + 4 == at && l[start].toInt() == 2
    private val shapes = ShapeCache()
    private var fxPool: Bitmap? = null
    private val tintFilters = HashMap<Int, android.graphics.ColorFilter>()
    private fun tintFilter(t: Int) = tintFilters.getOrPut(t) { android.graphics.PorterDuffColorFilter(t, PorterDuff.Mode.SRC_IN) }
    private val m = Matrix()
    private val src = Rect()
    private val dst = RectF()
    private val mv = FloatArray(9)

    private var layerAlpha = 1f

    private val grainCache get() = GrainTiles.cache
    /** مربعات الملمس من المحرك (تنبني مرة وحدة لكل نوع). */
    private fun grainShader(kind: Int): android.graphics.BitmapShader? = grainCache.getOrPut(kind) {
        val px = runCatching { Native.nGrainTile(kind) }.getOrNull() ?: return null
        val n = kotlin.math.sqrt(px.size.toDouble()).toInt()
        val bmp = Bitmap.createBitmap(px, n, n, Bitmap.Config.ARGB_8888)
        android.graphics.BitmapShader(bmp, android.graphics.Shader.TileMode.REPEAT, android.graphics.Shader.TileMode.REPEAT)
    }

    /** هل الطبقة (من الموضع k) بيها عنصر رسم واحد بس، بدون قناع أو مؤثرات؟ */
    private fun singleItem(list: FloatArray, start: Int): Boolean {
        var k = start; var n = 0
        while (k < list.size) {
            when (list[k].toInt()) {
                2 -> return n <= 1
                0 -> { n++; k += 8 + list[k + 7].toInt() * 2 }
                1 -> { n++; k += 15 }
                6 -> { n++; k += 11 + (list[k + 9].toInt() + 1) * (list[k + 10].toInt() + 1) * 2 }
                5 -> k += 8
                7 -> k += 2 + list[k + 1].toInt() * 3
                8 -> k += 2
                9 -> return false // ظل داخلي فوك التعبئة: الشفافية لازم تنطبق على الاثنين سوية
                else -> return false // قناع أو مؤثرات: نخليها بالطريقة الكاملة
            }
            if (n > 1) return false
        }
        return n <= 1
    }

    /** نمط دمج الطبقة: أندرويد 10 وفوق يدعم كل الأنماط؛ الأقدم يدعم 6 منها وبقيتها ترتسم عادي. */
    private fun setBlend(p: Paint, code: Float) {
        val c = code.toInt()
        if (android.os.Build.VERSION.SDK_INT >= 29) {
            p.blendMode = when (c) {
                1 -> android.graphics.BlendMode.MULTIPLY; 2 -> android.graphics.BlendMode.SCREEN; 3 -> android.graphics.BlendMode.PLUS
                4 -> android.graphics.BlendMode.OVERLAY; 5 -> android.graphics.BlendMode.DARKEN; 6 -> android.graphics.BlendMode.LIGHTEN
                7 -> android.graphics.BlendMode.COLOR_DODGE; 8 -> android.graphics.BlendMode.COLOR_BURN; 9 -> android.graphics.BlendMode.HARD_LIGHT
                10 -> android.graphics.BlendMode.SOFT_LIGHT; 11 -> android.graphics.BlendMode.DIFFERENCE; 12 -> android.graphics.BlendMode.EXCLUSION
                13 -> android.graphics.BlendMode.HUE; 14 -> android.graphics.BlendMode.SATURATION; 15 -> android.graphics.BlendMode.COLOR
                16 -> android.graphics.BlendMode.LUMINOSITY; else -> null
            }
        } else p.xfermode = when (c) {
            1 -> PorterDuffXfermode(PorterDuff.Mode.MULTIPLY); 2 -> PorterDuffXfermode(PorterDuff.Mode.SCREEN); 3 -> PorterDuffXfermode(PorterDuff.Mode.ADD)
            4 -> PorterDuffXfermode(PorterDuff.Mode.OVERLAY); 5 -> PorterDuffXfermode(PorterDuff.Mode.DARKEN); 6 -> PorterDuffXfermode(PorterDuff.Mode.LIGHTEN)
            else -> null
        }
    }
    private fun clearBlend(p: Paint) { if (android.os.Build.VERSION.SDK_INT >= 29) p.blendMode = null else p.xfermode = null }

    /** آخر رسمة بيها مؤثرات طبقة (تحتاج الصورة كاملة، ما تتقسم شرايط). */
    var usedFx = false
        private set

    /**
     * @param tint لون يستبدل ألوان الخطوط (لطبقات البصل)، 0 بدون.
     * @param alphaMul شفافية إضافية (للبصل).
     */
    fun draw(root: Canvas, list: FloatArray, bitmap: (Long) -> Bitmap?, tint: Int = 0, alphaMul: Float = 1f) {
        usedFx = false
        if (list.isEmpty()) return
        val n = list[0].toInt()
        var i = 1
        var saved = -1
        var canvas = root
        // طبقة بيها مؤثرات: تنرسم على صورة جانبية، وبنهايتها تنطبق المؤثرات وتنحط على اللوحة
        var fxBmp: Bitmap? = null
        var fx: FloatArray? = null
        var fxOp = 1f; var fxBl = 0f
        var lastOp = 1f; var lastBl = 0f
        var grad: FloatArray? = null
        var stops: Array<Pair<Float, Int>> = emptyArray()
        var tex = 0
        var shade: FloatArray? = null
        layerAlpha = 1f
        // الي برا المساحة المطلوبة ما ينرسم أصلاً (تكبير على وجه، شريط من الصورة، أو جزء تغير بس)
        val cuts = Cuts.of(list)
        if (cuts == null || !root.getClipBounds(seen)) seen.set(-BIG, -BIG, BIG, BIG)
        var fxKey = 0L
        fun flushFx() {
            val b = fxBmp ?: return
            @Suppress("DEPRECATION") val mtx = android.graphics.Matrix(root.matrix)
            applyFx(b, fx!!, matrixScale(root), mtx)
            root.save(); root.setMatrix(null)
            layerPaint.alpha = (fxOp.coerceIn(0f, 1f) * 255).toInt(); setBlend(layerPaint, fxBl)
            root.drawBitmap(b, 0f, 0f, layerPaint)
            root.restore(); clearBlend(layerPaint)
            // نفس الطبقة بمؤثراتها طلعت مرتين: نحتفظ بالنتيجة حتى ما تنحسب الضبابية والتوهج كل إطار
            if (fxKey != 0L) { if (fxKept.size < FX_KEEP && fxSeen.remove(fxKey)) { fxKept[fxKey] = b; fxPool = null } else { if (fxSeen.size > 64) fxSeen.clear(); fxSeen.add(fxKey) } }
            fxBmp = null; fx = null; canvas = root; fxKey = 0L
        }
        /** نتيجة محفوظة لطبقة المؤثرات k؟ ترسمها وترجع true. */
        fun keptFx(k: Int): Boolean {
            if (cuts == null || tint != 0) return false
            @Suppress("DEPRECATION") root.matrix.getValues(mv)
            var h = cuts.hash(k) * 31 + cuts.pictures(k, bitmap); for (v in mv) h = h * 1000003 + v.toRawBits(); h = h * 31 + root.width; h = h * 31 + root.height
            if (h == 0L) h = 1L
            val b = fxKept.remove(h)
            if (b == null) { fxKey = h; if (fxKept.size >= FX_KEEP) fxKept.remove(fxKept.keys.first()); return false }
            fxKept[h] = b
            root.save(); root.setMatrix(null); layerPaint.alpha = (fxOp.coerceIn(0f, 1f) * 255).toInt(); setBlend(layerPaint, fxBl)
            root.drawBitmap(b, 0f, 0f, layerPaint); root.restore(); clearBlend(layerPaint)
            return true
        }
        var left = n; var layer = -1
        while (left > 0 && i < list.size) {
            left--
            when (list[i].toInt()) {
                2 -> { // بداية طبقة
                    if (saved >= 0) { canvas.restoreToCount(saved); saved = -1 }
                    flushFx()
                    if (cuts != null) {
                        layer = cuts.at(i)
                        if (layer >= 0 && !cuts.touches(layer, seen.left - 1f, seen.top - 1f, seen.right + 1f, seen.bottom + 1f)) { left -= cuts.items[layer] - 1; i = cuts.end(layer); continue }
                    }
                    val op = list[i + 2] * alphaMul
                    val bl = list[i + 3]
                    lastOp = op; lastBl = bl
                    layerAlpha = 1f
                    if (op < 0.999f || bl != 0f) {
                        // طبقة شفافة بشكل واحد بس: الشفافية تنطبق على الشكل مباشرة بدل صورة جانبية بحجم الشاشة
                        // (saveLayer غالي جداً على معالجات الرسوم المتوسطة)
                        if (bl == 0f && singleItem(list, i + 4)) layerAlpha = op.coerceIn(0f, 1f)
                        else {
                            layerPaint.alpha = (op.coerceIn(0f, 1f) * 255).toInt()
                            setBlend(layerPaint, bl)
                            saved = canvas.saveLayer(null, layerPaint)
                        }
                    }
                    i += 4
                }
                4 -> { // مؤثرات الطبقة الحالية
                    usedFx = true
                    val cnt = list[i + 1].toInt()
                    fx = list.copyOfRange(i + 2, i + 2 + cnt * 7)
                    if (saved >= 0) { canvas.restoreToCount(saved); saved = -1 }
                    fxOp = lastOp; fxBl = lastBl
                    if (layer >= 0 && fxFirst(list, cuts!!.start[layer], i) && keptFx(layer)) { fx = null; var k = cuts.start[layer]; while (k < i) { left++; k = skip(list, k) }; left -= cuts.items[layer] - 1; i = cuts.end(layer); continue }
                    // صورة جانبية وحدة نعيد استخدامها (بدل صورة جديدة بحجم الشاشة كل إطار، الي تسبب تقطيع من تنظيف الذاكرة)
                    val rw = root.width.coerceAtLeast(1); val rh = root.height.coerceAtLeast(1)
                    val b = fxPool?.takeIf { !it.isRecycled && it.width == rw && it.height == rh }?.also { it.eraseColor(0) }
                        ?: Bitmap.createBitmap(rw, rh, Bitmap.Config.ARGB_8888).also { fxPool?.recycle(); fxPool = it }
                    @Suppress("DEPRECATION") val c = Canvas(b).also { it.setMatrix(root.matrix) }
                    fxBmp = b; canvas = c
                    i += 2 + cnt * 7
                }
                3 -> { // قناع الطبقة الحالية: نقص الرسم بشكل طبقة ثانية
                    val inv = list[i + 2] > 0.5f
                    val np = list[i + 3].toInt()
                    path.rewind()
                    var k = i + 4
                    repeat(np) {
                        val cnt = list[k].toInt(); k++
                        if (cnt > 0) {
                            path.moveTo(list[k], list[k + 1])
                            for (p in 1 until cnt) path.lineTo(list[k + p * 2], list[k + p * 2 + 1])
                            path.close()
                        }
                        k += cnt * 2
                    }
                    if (saved < 0) saved = canvas.save()
                    if (inv) { if (np > 0) { path.fillType = Path.FillType.INVERSE_WINDING; canvas.clipPath(path) } }
                    else { path.fillType = Path.FillType.WINDING; if (np > 0) canvas.clipPath(path) else canvas.clipRect(0f, 0f, 0f, 0f) }
                    i = k
                }
                9 -> { // حافة ناعمة وظل داخلي للتعبئة الجاية
                    shade = floatArrayOf(list[i + 1], list[i + 2], list[i + 3], list[i + 4], list[i + 5], list[i + 6])
                    i += 7
                }
                8 -> { // ملمس فرشاة للمضلع الجاي (طباشير، فحم، مائي، بخاخ، شمع)
                    tex = list[i + 1].toInt()
                    i += 2
                }
                7 -> { // ألوان وسطية للتدرج الجاي (تدرج بأكثر من لونين)
                    val n = list[i + 1].toInt()
                    stops = Array(n) { j -> list[i + 2 + j * 3] to ((list[i + 3 + j * 3].toInt() shl 16) or (list[i + 4 + j * 3].toInt() and 0xFFFF)) }
                    i += 2 + n * 3
                }
                5 -> { // تدرّج للمضلع الجاي
                    grad = floatArrayOf(list[i + 1], list[i + 2], list[i + 3], list[i + 4], list[i + 5], list[i + 6], list[i + 7])
                    i += 8
                }
                0 -> {
                    val color = (list[i + 3].toInt() shl 16) or (list[i + 4].toInt() and 0xFFFF)
                    val a = list[i + 5]
                    val cnt = list[i + 7].toInt()
                    val path = shapes.get(list, i + 8, cnt)
                    val base = if (tint != 0) (tint and 0x00FFFFFF) or (color and 0xFF000000.toInt()) else color
                    val ca = ((base ushr 24) and 0xFF) * a * layerAlpha
                    fill.color = base
                    fill.alpha = ca.toInt().coerceIn(0, 255)
                    val g = grad; grad = null
                    if (g != null && tint == 0 && g[0] > 1.5f) {
                        val c2 = (g[1].toInt() shl 16) or (g[2].toInt() and 0xFFFF)
                        fill.shader = patternShader((g[0] - 1f).roundToInt(), base, c2, g[3], g[4], g[5], g[6])
                        fill.color = 0xFFFFFFFF.toInt(); fill.alpha = (255 * a * layerAlpha).toInt().coerceIn(0, 255)
                    } else if (g != null && tint == 0) {
                        val c2 = (g[1].toInt() shl 16) or (g[2].toInt() and 0xFFFF)
                        val st = stops
                        val cols = IntArray(st.size + 2); val pos = FloatArray(st.size + 2)
                        cols[0] = base; pos[0] = 0f
                        st.forEachIndexed { j, (p, c) -> cols[j + 1] = c; pos[j + 1] = p }
                        cols[st.size + 1] = c2; pos[st.size + 1] = 1f
                        fill.shader = if (g[0] > 0.5f) android.graphics.RadialGradient(g[3], g[4], kotlin.math.hypot(g[5] - g[3], g[6] - g[4]).coerceAtLeast(1f), cols, pos, android.graphics.Shader.TileMode.CLAMP)
                            else android.graphics.LinearGradient(g[3], g[4], g[5], g[6], cols, pos, android.graphics.Shader.TileMode.CLAMP)
                        fill.color = 0xFFFFFFFF.toInt(); fill.alpha = (255 * a * layerAlpha).toInt().coerceIn(0, 255)
                    }
                    val gt = if (tex > 0 && g == null) grainShader(tex) else null
                    if (gt != null) {
                        // الحبيبات بيضاء بشفافية متفاوتة؛ نلونها بلون الخط (SRC_IN) فتبين فراغات الورق
                        fill.shader = gt
                        fill.colorFilter = android.graphics.PorterDuffColorFilter(base or 0xFF000000.toInt(), PorterDuff.Mode.SRC_IN)
                    }
                    val sh = shade; shade = null
                    // نفس ضبابية المحرك (سيغما = القيمة)؛ سكيا: سيغما = 0.577 × نصف القطر
                    if (sh != null && sh[0] >= 0.5f) fill.maskFilter = blurMask(sh[0])
                    canvas.drawPath(path, fill)
                    fill.shader = null
                    fill.colorFilter = null
                    fill.maskFilter = null
                    val shCol = if (sh != null) argb(sh[4], sh[5]) else 0
                    if (sh != null && (shCol ushr 24) > 0 && tint == 0 && cnt > 2) {
                        // نلون داخل الشكل كل مكان ما تغطيه نسخته المزاحة: إطار كبير جواه فتحة بشكل النسخة
                        var area = 0f; var x0 = Float.MAX_VALUE; var y0 = Float.MAX_VALUE; var x1 = -Float.MAX_VALUE; var y1 = -Float.MAX_VALUE
                        for (p in 0 until cnt) {
                            val a0 = i + 8 + p * 2; val b0 = i + 8 + ((p + 1) % cnt) * 2
                            area += list[a0] * list[b0 + 1] - list[b0] * list[a0 + 1]
                            x0 = minOf(x0, list[a0]); x1 = maxOf(x1, list[a0]); y0 = minOf(y0, list[a0 + 1]); y1 = maxOf(y1, list[a0 + 1])
                        }
                        val pad = kotlin.math.abs(sh[1]) + kotlin.math.abs(sh[2]) + sh[3] * 4f + 8f
                        shadePath.rewind()
                        shadePath.addPath(path, sh[1], sh[2])
                        shadePath.addRect(x0 - pad, y0 - pad, x1 + pad, y1 + pad, if (area > 0f) Path.Direction.CCW else Path.Direction.CW)
                        shadePath.fillType = Path.FillType.WINDING
                        val sv = canvas.save()
                        canvas.clipPath(path)
                        fill.color = shCol; fill.alpha = (((shCol ushr 24) and 0xFF) * a * layerAlpha).toInt().coerceIn(0, 255)
                        if (sh[3] >= 0.5f) fill.maskFilter = blurMask(sh[3])
                        canvas.drawPath(shadePath, fill)
                        fill.maskFilter = null
                        canvas.restoreToCount(sv)
                    }
                    stops = emptyArray()
                    tex = 0
                    i = i + 8 + cnt * 2
                }
                6 -> { // صورة بشبكة تشويه: نقص المنطقة ونرسمها بشبكة نقاط
                    val bmp = bitmap(list[i + 2].toLong())
                    val cols = list[i + 9].toInt(); val rows = list[i + 10].toInt()
                    val n = (cols + 1) * (rows + 1)
                    if (bmp != null && !bmp.isRecycled) {
                        val rx = list[i + 5].toInt(); val ry = list[i + 6].toInt(); val rw = list[i + 7].toInt().coerceAtLeast(1); val rh = list[i + 8].toInt().coerceAtLeast(1)
                        val key = "${list[i + 2].toLong()}:$rx:$ry:$rw:$rh"
                        val part = meshCache.getOrPut(key) {
                            if (rx == 0 && ry == 0 && rw == bmp.width && rh == bmp.height) bmp
                            else Bitmap.createBitmap(bmp, rx.coerceIn(0, bmp.width - 1), ry.coerceIn(0, bmp.height - 1), rw.coerceAtMost(bmp.width - rx), rh.coerceAtMost(bmp.height - ry))
                        }
                        val verts = FloatArray(n * 2) { list[i + 11 + it] }
                        img.alpha = (list[i + 3] * layerAlpha * 255).toInt().coerceIn(0, 255)
                        img.colorFilter = if (tint != 0) tintFilter(tint) else null
                        canvas.drawBitmapMesh(part, cols, rows, verts, 0, null, 0, img)
                    }
                    i += 11 + n * 2
                }
                1 -> {
                    val bmp = bitmap(list[i + 2].toLong())
                    if (bmp != null && !bmp.isRecycled) {
                        src.set(list[i + 5].toInt(), list[i + 6].toInt(), (list[i + 5] + list[i + 7]).toInt(), (list[i + 6] + list[i + 8]).toInt())
                        dst.set(0f, 0f, list[i + 7], list[i + 8])
                        val a = list[i + 9]; val b = list[i + 10]; val c = list[i + 11]; val d = list[i + 12]
                        mv[0] = a; mv[1] = c; mv[2] = list[i + 13]
                        mv[3] = b; mv[4] = d; mv[5] = list[i + 14]
                        mv[6] = 0f; mv[7] = 0f; mv[8] = 1f
                        m.setValues(mv)
                        canvas.save()
                        canvas.concat(m)
                        img.alpha = (list[i + 3] * layerAlpha * 255).toInt().coerceIn(0, 255)
                        img.colorFilter = if (tint != 0) tintFilter(tint) else null
                        canvas.drawBitmap(bmp, src, dst, img)
                        canvas.restore()
                    }
                    i += 15
                }
                else -> left = 0
            }
        }
        if (saved >= 0) canvas.restoreToCount(saved)
        flushFx()
    }

    /** نفس جدول FLARE بالمحرك: (موضع، نسبة حجم، شدة، لون). */
    private val FLARE = listOf(
        Quad(0f, 1f, 0.9f, 0xFFFFF1C8.toInt()), Quad(0f, 0.35f, 1f, 0xFFFFFFFF.toInt()), Quad(0.35f, 0.18f, 0.35f, 0xFF8FD3FF.toInt()),
        Quad(0.55f, 0.10f, 0.4f, 0xFFFFC36B.toInt()), Quad(0.8f, 0.28f, 0.22f, 0xFFB28CFF.toInt()), Quad(1f, 0.16f, 0.3f, 0xFF7CFFB2.toInt()), Quad(1.25f, 0.4f, 0.15f, 0xFFFF9A9A.toInt()))
    private data class Quad(val t: Float, val rk: Float, val a: Float, val col: Int)

    @Suppress("DEPRECATION")
    private fun matrixScale(c: Canvas): Float { val v = FloatArray(9); c.matrix.getValues(v); return kotlin.math.hypot(v[0], v[3]).coerceAtLeast(0.01f) }

    private val shadePath = Path()
    private val blurMasks = HashMap<Int, android.graphics.BlurMaskFilter>()
    private fun blurMask(sigma: Float) = blurMasks.getOrPut((sigma * 4f).roundToInt()) { android.graphics.BlurMaskFilter((sigma * 1.732f).coerceAtLeast(0.5f), android.graphics.BlurMaskFilter.Blur.NORMAL) }

    private fun argb(hi: Float, lo: Float): Int = (hi.toInt() shl 16) or (lo.toInt() and 0xFFFF)

    /** نفس مؤثرات النواة: ظل، توهج، ضبابية، ضبط ألوان (بالترتيب). */
    private fun applyFx(b: Bitmap, fx: FloatArray, sc: Float, mtx: android.graphics.Matrix = android.graphics.Matrix()) {
        fun map(x: Float, y: Float): FloatArray { val p = floatArrayOf(x, y); mtx.mapPoints(p); return p }
        var k = 0
        while (k + 7 <= fx.size) {
            val e = fx.copyOfRange(k, k + 7); k += 7
            when (e[0].toInt()) {
                1, 2 -> {
                    val r = (if (e[0].toInt() == 1) e[3] else e[1]) * sc
                    val dx = if (e[0].toInt() == 1) e[1] * sc else 0f; val dy = if (e[0].toInt() == 1) e[2] * sc else 0f
                    val strength = if (e[0].toInt() == 2) e[2] * 2f else 1f
                    val bp = Paint().apply { if (r >= 1f) maskFilter = android.graphics.BlurMaskFilter(r, android.graphics.BlurMaskFilter.Blur.NORMAL) }
                    val off = IntArray(2)
                    val alpha = b.extractAlpha(bp, off)
                    val out = Bitmap.createBitmap(b.width, b.height, Bitmap.Config.ARGB_8888)
                    val c = Canvas(out)
                    val col = argb(e[4], e[5])
                    val gp = Paint(Paint.FILTER_BITMAP_FLAG).apply { color = col }
                    var left = strength
                    while (left > 0f) { gp.alpha = (((col ushr 24) and 0xFF) * left.coerceAtMost(1f)).toInt(); c.drawBitmap(alpha, off[0] + dx, off[1] + dy, gp); left -= 1f }
                    c.drawBitmap(b, 0f, 0f, null)
                    alpha.recycle()
                    b.eraseColor(0); Canvas(b).drawBitmap(out, 0f, 0f, null); out.recycle()
                }
                3 -> {
                    val r = e[1] * sc
                    if (r >= 1f) {
                        val f = (r / 2f).coerceIn(1f, 32f)
                        val small = Bitmap.createScaledBitmap(b, (b.width / f).toInt().coerceAtLeast(1), (b.height / f).toInt().coerceAtLeast(1), true)
                        val big = Bitmap.createScaledBitmap(small, b.width, b.height, true)
                        b.eraseColor(0); Canvas(b).drawBitmap(big, 0f, 0f, null); small.recycle(); if (big != small) big.recycle()
                    }
                }
                5 -> { // ضبابية حركة: نسخ مزاحة على طول الاتجاه
                    val n = (e[2] * sc).toInt().coerceIn(1, 200)
                    if (n >= 2) {
                        val a = Math.toRadians(e[1].toDouble()); val dx = kotlin.math.cos(a).toFloat(); val dy = kotlin.math.sin(a).toFloat()
                        val copy = b.copy(Bitmap.Config.ARGB_8888, false); b.eraseColor(0)
                        val c = Canvas(b); val p = Paint(Paint.FILTER_BITMAP_FLAG).apply { xfermode = PorterDuffXfermode(PorterDuff.Mode.ADD) }
                        val steps = n.coerceAtMost(48); p.alpha = (255f / steps).toInt().coerceAtLeast(1)
                        for (k in 0 until steps) { val t = (k - (steps - 1) / 2f) * n / steps; c.drawBitmap(copy, dx * t, dy * t, p) }
                        copy.recycle()
                    }
                }
                7 -> { // موجة: كل سطر يتزاح أفقياً
                    val amp = e[1] * sc; val len = (e[2] * sc).coerceAtLeast(2f); val ph = e[3]
                    val copy = b.copy(Bitmap.Config.ARGB_8888, false); b.eraseColor(0); val c = Canvas(b)
                    val band = 2
                    var y = 0
                    while (y < b.height) {
                        val dx = amp * kotlin.math.sin(((y / len) + ph) * 2 * Math.PI).toFloat()
                        val r = android.graphics.Rect(0, y, b.width, minOf(b.height, y + band))
                        c.drawBitmap(copy, r, android.graphics.RectF(r.left + dx, r.top.toFloat(), r.right + dx, r.bottom.toFloat()), null)
                        y += band
                    }
                    copy.recycle()
                }
                8 -> { // ضجيج
                    val amt = (e[1] * 255).toInt(); val mono = e[2] > 0.5f; val rnd = java.util.Random(e[3].toLong() * 7919 + 13)
                    val px = IntArray(b.width * b.height); b.getPixels(px, 0, b.width, 0, 0, b.width, b.height)
                    for (i in px.indices) {
                        val c0 = px[i]; val a = c0 ushr 24; if (a == 0) continue
                        val n = if (mono) rnd.nextInt(2 * amt + 1) - amt else 0
                        fun ch(v: Int) = (v + (if (mono) n else rnd.nextInt(2 * amt + 1) - amt)).coerceIn(0, 255)
                        px[i] = (a shl 24) or (ch((c0 shr 16) and 255) shl 16) or (ch((c0 shr 8) and 255) shl 8) or ch(c0 and 255)
                    }
                    b.setPixels(px, 0, b.width, 0, 0, b.width, b.height)
                }
                9 -> { // حذف لون
                    val col = (e[1].toInt() shl 16) or (e[2].toInt() and 0xFFFF)
                    val kr = (col shr 16) and 255; val kg = (col shr 8) and 255; val kb = col and 255
                    val tol = e[3]; val soft = e[4].coerceAtLeast(1e-3f)
                    val px = IntArray(b.width * b.height); b.getPixels(px, 0, b.width, 0, 0, b.width, b.height)
                    for (i in px.indices) {
                        val c0 = px[i]; val a = c0 ushr 24; if (a == 0) continue
                        val d = kotlin.math.sqrt(((((c0 shr 16) and 255) - kr) * (((c0 shr 16) and 255) - kr) + (((c0 shr 8) and 255) - kg) * (((c0 shr 8) and 255) - kg) + ((c0 and 255) - kb) * ((c0 and 255) - kb)).toFloat()) / (255f * 1.7320508f)
                        val k = ((d - tol) / soft).coerceIn(0f, 1f)
                        if (k < 1f) px[i] = ((a * k).toInt() shl 24) or (c0 and 0xFFFFFF)
                    }
                    b.setPixels(px, 0, b.width, 0, 0, b.width, b.height)
                }
                12 -> { // وهج العدسة (نفس عناصر المحرك FLARE)
                    val l = map(e[1], e[2]); val size = e[3] * sc; val str = e[4]
                    val cx = b.width / 2f; val cy = b.height / 2f
                    val c = Canvas(b); val pt = Paint(Paint.ANTI_ALIAS_FLAG).apply { xfermode = android.graphics.PorterDuffXfermode(android.graphics.PorterDuff.Mode.ADD) }
                    FLARE.forEach { (t, rk, a, col) ->
                        val x = l[0] + 2f * (cx - l[0]) * t; val y = l[1] + 2f * (cy - l[1]) * t; val r = size * rk
                        if (r >= 0.5f) {
                            val k = (a * str).coerceIn(0f, 1f); val base = col and 0xFFFFFF
                            val stops = FloatArray(6) { it / 5f }
                            val cols = IntArray(6) { i -> val f = 1f - stops[i]; ((k * f * f * 255).toInt().coerceIn(0, 255) shl 24) or base }
                            pt.shader = android.graphics.RadialGradient(x, y, r, cols, stops, android.graphics.Shader.TileMode.CLAMP)
                            c.drawCircle(x, y, r, pt)
                        }
                    }
                }
                13 -> { // قوس قزح: بنفسجي جوه → أحمر برّه
                    val o = map(e[1], e[2]); val r = e[3] * sc; val w = (e[4] * sc).coerceAtLeast(1f); val op = e[5]
                    val outer = r + w / 2f; val inner = (r - w / 2f).coerceAtLeast(0f)
                    val n = 12; val cols = IntArray(n + 2); val pos = FloatArray(n + 2)
                    cols[0] = 0; pos[0] = inner / outer
                    for (i in 0 until n) { val t = (i + 0.5f) / n; val a = (op * kotlin.math.sin(Math.PI * t).toFloat() * 255).toInt().coerceIn(0, 255)
                        cols[i + 1] = android.graphics.Color.HSVToColor(a, floatArrayOf((1f - t) * 270f, 0.85f, 1f)); pos[i + 1] = (inner + w * t) / outer }
                    cols[n + 1] = 0; pos[n + 1] = 1f
                    val pt = Paint(Paint.ANTI_ALIAS_FLAG).apply { shader = android.graphics.RadialGradient(o[0], o[1], outer, cols, pos, android.graphics.Shader.TileMode.CLAMP) }
                    Canvas(b).drawCircle(o[0], o[1], outer, pt)
                }
                10 -> { // تبلور (نفس معادلة المحرك)
                    val sz = (e[1] * sc).coerceAtLeast(2f); val w = b.width; val h = b.height
                    val src = IntArray(w * h); b.getPixels(src, 0, w, 0, 0, w, h); val out = IntArray(w * h)
                    fun seed(gx: Int, gy: Int): Long {
                        var hh = (gx * 73856093) xor (gy * 19349663) xor 0x5bd1e995
                        hh = hh xor (hh ushr 13); hh *= 0x5bd1e995; hh = hh xor (hh ushr 15)
                        val fx = (hh and 0xFFFF) / 65535f; val fy = (hh ushr 16) / 65535f
                        val cx = ((gx + 0.15f + 0.7f * fx) * sz).toInt().coerceIn(0, w - 1); val cy = ((gy + 0.15f + 0.7f * fy) * sz).toInt().coerceIn(0, h - 1)
                        return (cx.toLong() shl 32) or cy.toLong()
                    }
                    for (y in 0 until h) for (x in 0 until w) {
                        val gx = kotlin.math.floor(x / sz).toInt(); val gy = kotlin.math.floor(y / sz).toInt()
                        var bd = Float.MAX_VALUE; var bi = 0
                        for (oy in -1..1) for (ox in -1..1) {
                            val sd = seed(gx + ox, gy + oy); val cx = (sd ushr 32).toInt(); val cy = (sd and 0xFFFFFFFFL).toInt()
                            val d = ((cx - x) * (cx - x) + (cy - y) * (cy - y)).toFloat()
                            if (d < bd) { bd = d; bi = cy * w + cx }
                        }
                        out[y * w + x] = src[bi]
                    }
                    b.setPixels(out, 0, w, 0, 0, w, h)
                }
                11 -> { // ملصق: تقليل الدرجات
                    val n = e[1].coerceIn(2f, 64f).let { kotlin.math.round(it) } - 1f
                    val px = IntArray(b.width * b.height); b.getPixels(px, 0, b.width, 0, 0, b.width, b.height)
                    fun q(v: Int) = (kotlin.math.round(v / 255f * n) / n * 255f).toInt()
                    for (i in px.indices) { val c0 = px[i]; if (c0 ushr 24 == 0) continue
                        px[i] = (c0 and 0xFF000000.toInt()) or (q((c0 shr 16) and 255) shl 16) or (q((c0 shr 8) and 255) shl 8) or q(c0 and 255) }
                    b.setPixels(px, 0, b.width, 0, 0, b.width, b.height)
                }
                6 -> { // بكسلة
                    val s2 = (e[1] * sc).coerceAtLeast(1f)
                    if (s2 >= 2f) {
                        val small = Bitmap.createScaledBitmap(b, (b.width / s2).toInt().coerceAtLeast(1), (b.height / s2).toInt().coerceAtLeast(1), true)
                        val big = Bitmap.createScaledBitmap(small, b.width, b.height, false)
                        b.eraseColor(0); Canvas(b).drawBitmap(big, 0f, 0f, null); small.recycle(); if (big != small) big.recycle()
                    }
                }
                4 -> {
                    val br = e[1]; val ct = e[2]; val sat = e[3]; val hue = Math.toRadians(e[4].toDouble())
                    val cs = kotlin.math.cos(hue).toFloat(); val sn = kotlin.math.sin(hue).toFloat()
                    val h = android.graphics.ColorMatrix(floatArrayOf(
                        0.213f + cs * 0.787f - sn * 0.213f, 0.715f - cs * 0.715f - sn * 0.715f, 0.072f - cs * 0.072f + sn * 0.928f, 0f, 0f,
                        0.213f - cs * 0.213f + sn * 0.143f, 0.715f + cs * 0.285f + sn * 0.140f, 0.072f - cs * 0.072f - sn * 0.283f, 0f, 0f,
                        0.213f - cs * 0.213f - sn * 0.787f, 0.715f - cs * 0.715f + sn * 0.715f, 0.072f + cs * 0.928f + sn * 0.072f, 0f, 0f,
                        0f, 0f, 0f, 1f, 0f))
                    val sm = android.graphics.ColorMatrix().apply { setSaturation(1f + sat) }
                    val c1 = 1f + ct; val t = (0.5f * (1f - c1) + br) * 255f
                    val cm = android.graphics.ColorMatrix(floatArrayOf(c1, 0f, 0f, 0f, t, 0f, c1, 0f, 0f, t, 0f, 0f, c1, 0f, t, 0f, 0f, 0f, 1f, 0f))
                    val all = android.graphics.ColorMatrix(h); all.postConcat(sm); all.postConcat(cm)
                    val copy = b.copy(Bitmap.Config.ARGB_8888, false)
                    b.eraseColor(0); Canvas(b).drawBitmap(copy, 0f, 0f, Paint().apply { colorFilter = android.graphics.ColorMatrixColorFilter(all) }); copy.recycle()
                }
            }
        }
    }

    /** إطار كامل على Bitmap (للتصدير والصور المصغّرة). */
    fun renderFrame(p: Project, frame: Float, scale: Float = 1f, transparent: Boolean = false): Bitmap {
        val s = p.summary
        val w = (s.width * scale).toInt().coerceAtLeast(1)
        val h = (s.height * scale).toInt().coerceAtLeast(1)
        val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val c = Canvas(bmp)
        if (!transparent) c.drawColor(s.background)
        c.scale(scale, scale)
        draw(c, p.drawList(frame), p::bitmap)
        return bmp
    }
}

/** مربعات ملمس الفرش مشتركة بين كل الرسامين. */
internal object GrainTiles { val cache = java.util.concurrent.ConcurrentHashMap<Int, android.graphics.BitmapShader>() }
