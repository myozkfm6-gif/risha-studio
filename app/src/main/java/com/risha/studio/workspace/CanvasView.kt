package com.risha.studio.workspace

import android.graphics.Paint
import androidx.compose.runtime.getValue
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import com.risha.studio.engine.Renderer
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin

/** تحويل العرض: إزاحة، تكبير، دوران حول مركز اللوحة. */
data class View(val ox: Float = 0f, val oy: Float = 0f, val scale: Float = 1f, val rot: Float = 0f, val flipW: Float = 0f, val flipH: Float = 0f) {
    /** العرض مقلوب (فحص المراية): flipW = عرض المشروع، 0 = مو مقلوب. الرسمة نفسها ما تتغير. */
    val flipped get() = flipW > 0f
    /** مقلوب فوق ↔ جوه: flipH = طول المشروع. */
    val flippedV get() = flipH > 0f
    fun toDoc(x: Float, y: Float): Pair<Float, Float> {
        val dx = (x - ox) / scale; val dy = (y - oy) / scale
        val c = cos(-rot); val s = sin(-rot)
        val px = dx * c - dy * s
        val py = dx * s + dy * c
        return (if (flipped) flipW - px else px) to (if (flippedV) flipH - py else py)
    }
    fun toScreen(x0: Float, y0: Float): Pair<Float, Float> {
        val x = if (flipped) flipW - x0 else x0
        val y = if (flippedV) flipH - y0 else y0
        val c = cos(rot); val s = sin(rot)
        return (ox + (x * c - y * s) * scale) to (oy + (x * s + y * c) * scale)
    }
}

/** مستقبل الإيماءات: إصبع/قلم واحد = أداة؛ إصبعان = تكبير وتحريك ودوران للعرض. */
interface CanvasInput {
    fun down(x: Float, y: Float, p: Float, stylus: Boolean): Boolean
    fun move(x: Float, y: Float, p: Float)
    fun up()
    fun cancel()
    /** الرسم يحتاج كل النقاط التاريخية؛ سحب العظام والمقابض يكفيه آخر مكان (أمر واحد بالإطار بدل كذا أمر). */
    val wantsHistory: Boolean get() = true
}

private val rendererTL = ThreadLocal.withInitial { Renderer() }
private val grayPaint = android.graphics.Paint().apply { colorFilter = android.graphics.ColorMatrixColorFilter(android.graphics.ColorMatrix().apply { setSaturation(0f) }) }

@Composable
fun DocCanvas(
    st: WorkState,
    input: CanvasInput,
    onView: (View) -> Unit,
    modifier: Modifier = Modifier,
) {
    val renderer = rendererTL.get()!!
    val bg = Paint().apply { style = Paint.Style.FILL }
    val shadow = Paint().apply { color = 0x22000000; style = Paint.Style.FILL }
    val line = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeCap = Paint.Cap.ROUND; strokeJoin = Paint.Join.ROUND }
    val fillP = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
    val labelP = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL; isFakeBoldText = true; setShadowLayer(3f, 0f, 0f, 0xCC000000.toInt()) }
    // مسار الحركة: طرف العظمة المختارة (أو الجذر) عبر كل الإطارات
    // بخيط ثاني: شخصية بمئات العظام × مئات الإطارات جانت توگف الشاشة بعد كل تعديل
    val path by androidx.compose.runtime.produceState<FloatArray?>(null, st.tick, st.selBone, st.showPaths) {
        if (!st.showPaths) { value = null; return@produceState }
        val n = st.project.summary.frames.coerceAtMost(600); val sel = st.selBone
        value = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.Default) { runCatching {
            val pts = FloatArray(n * 2)
            for (f in 0 until n) {
                kotlinx.coroutines.yield()
                val b = st.project.bones(f.toFloat())
                val cnt = if (b.isEmpty()) 0 else b[0].toInt()
                if (cnt == 0) return@runCatching null
                val k = (0 until cnt).firstOrNull { b[1 + it * 8].toLong() == sel } ?: 0
                pts[f * 2] = b[1 + k * 8 + 3]; pts[f * 2 + 1] = b[1 + k * 8 + 4]
            }
            pts
        }.onFailure { if (it is kotlinx.coroutines.CancellationException) throw it }.getOrNull() }
    }
    // قوس طرف العظمة المختارة
    val arc by androidx.compose.runtime.produceState<FloatArray?>(null, st.tick, st.selBone, st.motionArc) {
        val bone = st.selBone
        value = if (!st.motionArc || bone == null) null else kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.Default) { runCatching {
            val a = st.project.query("motion_arc", org.json.JSONObject().put("bone", bone)) as org.json.JSONArray
            FloatArray(a.length() * 2).also { o -> for (i in 0 until a.length()) { o[i * 2] = a.getJSONArray(i).getDouble(0).toFloat(); o[i * 2 + 1] = a.getJSONArray(i).getDouble(1).toFloat() } }
        }.getOrNull() }
    }
    // فيديو المرجع: صورته عند وقت الإطار الحالي، تنفك بخيط ثاني
    val rctx = androidx.compose.ui.platform.LocalContext.current
    val reader = androidx.compose.runtime.remember(st.refVideo) { st.refVideo?.let { u -> runCatching { com.risha.studio.film.VideoReader(rctx, u.toString()) }.onFailure { st.message = "ما گدرت أفتح الفيديو" }.getOrNull() } }
    androidx.compose.runtime.DisposableEffect(reader) { onDispose { reader?.close() } }
    val refShot by androidx.compose.runtime.produceState<android.graphics.Bitmap?>(null, reader, st.frame) {
        value = reader?.let { r -> kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) { runCatching { r.at(st.frame / st.project.summary.fps.coerceAtLeast(1).toFloat(), 960)?.copy(android.graphics.Bitmap.Config.ARGB_8888, false) }.getOrNull() } }
    }
    // اللوحة بطبقة محفوظة: إذا ما تغيرت، أي حركة فوگها (الماوس، القوائم) ما تعيد رسم آلاف الخطوط
    Canvas(modifier.fillMaxSize().graphicsLayer { compositingStrategy = androidx.compose.ui.graphics.CompositingStrategy.Offscreen }.pointerInput(st.palmReject) {
        awaitPointerEventScope {
            while (true) {
                // انتظار أول لمسة
                var ev = awaitPointerEvent()
                val first = ev.changes.firstOrNull { it.pressed } ?: continue
                val stylus = first.type == PointerType.Stylus || first.type == PointerType.Eraser
                val fingerPansOnly = st.palmReject && !stylus
                var drawing = !fingerPansOnly && input.down(first.position.x, first.position.y, first.pressure.takeIf { stylus } ?: 1f, stylus)
                var multi = fingerPansOnly
                var lastC = Offset.Zero; var lastD = 0f; var lastA = 0f
                fun gesture(): Triple<Offset, Float, Float>? {
                    val ps = ev.changes.filter { it.pressed }
                    if (ps.size < 2 && !fingerPansOnly) return null
                    if (ps.isEmpty()) return null
                    if (ps.size == 1) return Triple(ps[0].position, 0f, 0f)
                    val a = ps[0].position; val b = ps[1].position
                    return Triple((a + b) / 2f, hypot(b.x - a.x, b.y - a.y), atan2(b.y - a.y, b.x - a.x))
                }
                gesture()?.let { lastC = it.first; lastD = it.second; lastA = it.third }
                // للنقرات: كم إصبع، شكد طالت، وشكد تحركت
                val began = first.uptimeMillis
                var fingers = 1; var moved = 0f; var ended = began
                val starts = mutableMapOf(first.id to first.position)
                var viewing = false
                var flipFrom = -1; var flipX = 0f
                while (true) {
                    ev = awaitPointerEvent()
                    val pressed = ev.changes.filter { it.pressed }
                    ev.changes.forEach { ch ->
                        ended = maxOf(ended, ch.uptimeMillis)
                        val from = starts.getOrPut(ch.id) { ch.position }
                        moved = maxOf(moved, TapGestures.far(ch.position.x - from.x, ch.position.y - from.y))
                    }
                    if (!stylus) fingers = maxOf(fingers, pressed.size)
                    if (pressed.isEmpty()) {
                        if (drawing) input.up()
                        if (flipFrom >= 0) st.frame = flipFrom
                        else if (st.tapGestures && !stylus) TapGestures.tap(fingers, ended - began, moved, viewConfiguration.touchSlop)?.let { st.tapped(it) }
                        break
                    }
                    if (pressed.size >= 2 && !multi) {
                        // إصبع ثاني: إلغاء الضربة الجارية والتحول للعرض
                        if (drawing) input.cancel(); drawing = false; multi = true
                        gesture()?.let { lastC = it.first; lastD = it.second; lastA = it.third }
                        continue
                    }
                    if (multi && st.tapGestures && fingers >= 3) {
                        // سحب بثلاثة: تقليب، وبدون تكبير أو تحريك
                        val x = pressed.map { it.position.x }.average().toFloat()
                        if (flipFrom < 0 && moved > viewConfiguration.touchSlop) { st.playing = false; flipFrom = st.frame; flipX = x }
                        if (flipFrom >= 0) st.frame = TapGestures.flip(st.layer?.cells?.map { it.frame }.orEmpty(), st.project.summary.frames, flipFrom, ((x - flipX) / (22f * density)).toInt())
                        ev.changes.forEach { it.consume() }
                        continue
                    }
                    if (multi) {
                        val g = gesture() ?: continue
                        val (c, d, a) = g
                        // ما نحرك اللوحة إلا بعد ما تتحرك الأصابع فعلاً، حتى النقرة ما ترجفها
                        if (!viewing && st.tapGestures && moved <= viewConfiguration.touchSlop) { lastC = c; lastD = d; lastA = a; continue }
                        viewing = true
                        val v = st.view
                        val k = if (lastD > 0f && d > 0f) (d / lastD).coerceIn(0.8f, 1.25f) else 1f
                        val da = if (lastD > 0f && d > 0f) a - lastA else 0f
                        val ns = (v.scale * k).coerceIn(0.05f, 40f)
                        val kk = ns / v.scale
                        // دوران وتكبير حول مركز الإيماءة
                        val cs = cos(da); val sn = sin(da)
                        val rx = (v.ox - lastC.x) * kk; val ry = (v.oy - lastC.y) * kk
                        onView(View(c.x + rx * cs - ry * sn, c.y + rx * sn + ry * cs, ns, if (st.allowRotate) v.rot + da else v.rot))
                        lastC = c; lastD = d; lastA = a
                        ev.changes.forEach { it.consume() }
                        continue
                    }
                    if (drawing) {
                        val ch = pressed.first()
                        // نقاط تاريخية = خط أنعم على الشاشات السريعة
                        if (input.wantsHistory) ch.historical.forEach { h -> input.move(h.position.x, h.position.y, if (stylus) first.pressure else 1f) }
                        if (ch.positionChanged()) input.move(ch.position.x, ch.position.y, if (stylus) ch.pressure.coerceIn(0.05f, 1f) else 1f)
                        ch.consume()
                    }
                    if (ev.type == PointerEventType.Release && pressed.isEmpty()) break
                }
            }
        }
    }) {
        @Suppress("UNUSED_EXPRESSION") st.tick; st.uiTick // يعيد الرسم عند كل تغيير
        @Suppress("UNUSED_EXPRESSION") st.liveTick // وأثناء السحب الحي
        val s = st.project.summary
        drawIntoCanvas { cc ->
            val c = cc.nativeCanvas
            c.save()
            c.translate(st.view.ox, st.view.oy)
            c.rotate(Math.toDegrees(st.view.rot.toDouble()).toFloat())
            c.scale(st.view.scale, st.view.scale)
            if (st.view.flipped) { c.translate(st.view.flipW, 0f); c.scale(-1f, 1f) }
            if (st.view.flippedV) { c.translate(0f, st.view.flipH); c.scale(1f, -1f) }
            // العرض الرمادي: يبين الضوء والظل بدون ألوان (للعرض بس)
            val grayLayer = if (st.grayView) c.saveLayer(null, grayPaint) else -1
            if (!st.clean) c.drawRect(6f / st.view.scale, 8f / st.view.scale, s.width + 6f / st.view.scale, s.height + 8f / st.view.scale, shadow)
            bg.color = if (st.clean && st.cleanBg != 0) st.cleanBg else s.background
            c.drawRect(0f, 0f, s.width.toFloat(), s.height.toFloat(), bg)
            c.save(); c.clipRect(0f, 0f, s.width.toFloat(), s.height.toFloat())
            val fr = st.frame.toFloat()
            // قبل = أحمر، بعد = أزرق، والأبعد أخف
            val ghosts = if (st.onion && !st.playing && !st.clean) st.onionFrames().map { (sf, a) ->
                SceneRenderer.Ghost(kotlin.math.abs(sf) - 1, if (sf < 0) st.onionPast else st.onionNext, a, sf < 0 && (st.traceDx != 0f || st.traceDy != 0f || st.traceRot != 0f))
            } else emptyList()
            // المشهد الثقيل: ينرسم بخيط ثاني، وهنا نعرض آخر صورة جاهزة بس
            val table = st.lightTable && st.mode == Mode.Draw && !st.playing && !st.clean
            val far = !table && st.scene.heavy && size.width > 0f && run {
                st.scene.request(SceneRenderer.Req(st.drawKey, st.frame, st.view, size.width.toInt(), size.height.toInt(), ghosts,
                    listOf(st.traceDx, st.traceDy, st.traceRot), st.playing))
                st.scene.draw(c)
            }
            if (!far) {
                ghosts.forEach { g ->
                    if (g.shifted) { c.save(); c.translate(st.traceDx, st.traceDy); c.rotate(st.traceRot, s.width / 2f, s.height / 2f) }
                    renderer.draw(c, st.cachedDrawList(g.frame), st.project::bitmap, g.tint, g.alpha)
                    if (g.shifted) c.restore()
                }
                runCatching {
                    if (table) {
                        renderer.draw(c, st.cachedDrawList(st.frame), st.project::bitmap, 0, 0.28f)
                        renderer.draw(c, st.project.drawList(fr, st.layerId), st.project::bitmap)
                    } else renderer.draw(c, st.cachedDrawList(st.frame), st.project::bitmap)
                }
                    .onFailure { android.util.Log.w("Risha", "draw failed", it) }
            }
            if (grayLayer >= 0) c.restoreToCount(grayLayer)
            // المرجع فوق الرسم بشفافية حتى تتبعه (للعرض بس، ما يدخل بالتصدير)
            if (!st.clean) refShot?.let { b ->
                val f = minOf(s.width / b.width.toFloat(), s.height / b.height.toFloat())
                val w = b.width * f; val h = b.height * f
                fillP.color = -1; fillP.alpha = (st.refAlpha * 255).toInt()
                c.drawBitmap(b, null, android.graphics.RectF((s.width - w) / 2, (s.height - h) / 2, (s.width + w) / 2, (s.height + h) / 2), fillP)
                fillP.alpha = 255
            }
            if (st.guides != 0 && !st.clean) {
                val w = s.width.toFloat(); val h = s.height.toFloat()
                line.strokeWidth = 1.4f / st.view.scale
                if (st.guides and 1 != 0) {
                    line.color = 0xFF16B8C8.toInt(); line.alpha = 180
                    for (i in 1..2) { c.drawLine(w * i / 3, 0f, w * i / 3, h, line); c.drawLine(0f, h * i / 3, w, h * i / 3, line) }
                }
                if (st.guides and 2 != 0) {
                    // الأكشن 5٪ من كل جهة، والنصوص 10٪
                    line.color = 0xFFFF9F1C.toInt(); line.alpha = 200
                    c.drawRect(w * 0.05f, h * 0.05f, w * 0.95f, h * 0.95f, line)
                    line.color = 0xFFF43D4E.toInt(); line.alpha = 200
                    c.drawRect(w * 0.1f, h * 0.1f, w * 0.9f, h * 0.9f, line)
                }
            }
            if (st.showGrid && !st.clean) {
                line.color = 0x405B124F; line.alpha = 70; line.strokeWidth = 1f / st.view.scale
                var gx = 0f; while (gx <= s.width) { c.drawLine(gx, 0f, gx, s.height.toFloat(), line); gx += 50f }
                var gy = 0f; while (gy <= s.height) { c.drawLine(0f, gy, s.width.toFloat(), gy, line); gy += 50f }
                line.alpha = 150; line.strokeWidth = 1.6f / st.view.scale
                c.drawLine(s.width / 2f, 0f, s.width / 2f, s.height.toFloat(), line); c.drawLine(0f, s.height / 2f, s.width.toFloat(), s.height / 2f, line)
            }
            if (st.ruler == 4) st.curveRuler?.let { cr ->
                // المسطرة المنحنية: خط أزرق متقطع
                line.color = 0xFF2EA8E6.toInt(); line.alpha = 200; line.strokeWidth = 3f / st.view.scale
                line.pathEffect = android.graphics.DashPathEffect(floatArrayOf(12f / st.view.scale, 8f / st.view.scale), 0f)
                val pp = android.graphics.Path(); pp.moveTo(cr[0], cr[1]); var i = 2; while (i + 1 < cr.size) { pp.lineTo(cr[i], cr[i + 1]); i += 2 }
                c.drawPath(pp, line); line.pathEffect = null
            }
            // نقاط أداة القلم
            if (st.mode == Mode.Draw && st.tool == Tool.Pen && st.penPts.isNotEmpty()) {
                fillP.color = 0xFFFFFFFF.toInt(); fillP.alpha = 255; line.color = 0xFF9B2C7A.toInt(); line.alpha = 255; line.strokeWidth = 2f / st.view.scale
                st.penPts.forEachIndexed { k, q -> val r = (if (k == 0) 9f else 6f) / st.view.scale; c.drawCircle(q.first, q.second, r, fillP); c.drawCircle(q.first, q.second, r, line) }
            }
            st.ref3d?.let { r -> line.color = 0xFF7A4CC2.toInt(); line.alpha = 170; line.strokeWidth = 1.6f / st.view.scale
                r.segments2d(s.width.toFloat(), s.height.toFloat()).forEach { g -> c.drawLine(g[0], g[1], g[2], g[3], line) } }
            if (st.ruler in 1..3) {
                // خطوط المسطرة: أشعة من نقاط التلاشي أو خطوط متوازية
                line.color = 0xFF2EA8E6.toInt(); line.alpha = 90; line.strokeWidth = 1.2f / st.view.scale
                val w = s.width.toFloat(); val h = s.height.toFloat(); val hy = st.horizon * h
                if (st.ruler >= 2) {
                    c.drawLine(0f, hy, w, hy, line)
                    val vps = if (st.ruler == 2) listOf(st.vp1x * w) else listOf(st.vp1x * w, st.vp2x * w)
                    vps.forEach { vx -> for (k in 0 until 24) { val a = Math.PI * 2 * k / 24; c.drawLine(vx, hy, vx + (kotlin.math.cos(a) * 3 * (w + h)).toFloat(), hy + (kotlin.math.sin(a) * 3 * (w + h)).toFloat(), line) } }
                } else {
                    val a = Math.toRadians(st.rulerAngle.toDouble()); val dx = kotlin.math.cos(a).toFloat(); val dy = kotlin.math.sin(a).toFloat()
                    var k = -(w + h); while (k <= w + h) { val cx = w / 2 - dy * k; val cy = h / 2 + dx * k; c.drawLine(cx - dx * 2 * (w + h), cy - dy * 2 * (w + h), cx + dx * 2 * (w + h), cy + dy * 2 * (w + h), line); k += 80f }
                }
            }
            c.restore()
            // مسار الحركة ومعاينة الضربة الجارية: كلها داخل الورقة، وويا كاميرا المشهد
            c.save(); c.clipRect(0f, 0f, s.width.toFloat(), s.height.toFloat())
            val camM = st.camera(st.frame); val k = st.view.scale * st.cameraZoom
            c.concat(camM)
            arc?.let { pts ->
                if (pts.size >= 4) {
                    line.color = 0xFF16A085.toInt(); line.alpha = 230; line.strokeWidth = 2f / k
                    val ap = android.graphics.Path(); ap.moveTo(pts[0], pts[1])
                    for (i in 1 until pts.size / 2) ap.lineTo(pts[i * 2], pts[i * 2 + 1])
                    c.drawPath(ap, line)
                    fillP.color = 0xFF16A085.toInt(); fillP.alpha = 255
                    for (i in 0 until pts.size / 2) c.drawCircle(pts[i * 2], pts[i * 2 + 1], (if (i == st.frame) 7f else 2.5f) / k, fillP)
                }
            }
            path?.let { pts ->
                if (pts.size >= 4) {
                    line.color = 0xFF2EA8E6.toInt(); line.alpha = 220; line.strokeWidth = 2f / k
                    val pp = android.graphics.Path(); pp.moveTo(pts[0], pts[1])
                    var i = 2; while (i + 1 < pts.size) { pp.lineTo(pts[i], pts[i + 1]); i += 2 }
                    c.drawPath(pp, line)
                    fillP.color = 0xFF2EA8E6.toInt(); fillP.alpha = 255
                    i = 0; while (i + 1 < pts.size) { c.drawCircle(pts[i], pts[i + 1], (if (i / 2 == st.frame) 6f else 2.2f) / k, fillP); i += 2 }
                }
            }
            // معاينة الضربة الجارية
            (st.preview ?: st.ghost.takeIf { far })?.let { pv ->
                line.color = pv.color; line.alpha = (pv.alpha * 255).toInt(); line.strokeWidth = pv.width
                if (pv.points.size >= 2) {
                    val path = android.graphics.Path()
                    path.moveTo(pv.points[0], pv.points[1])
                    var i = 2
                    while (i + 1 < pv.points.size) { path.lineTo(pv.points[i], pv.points[i + 1]); i += 2 }
                    if (pv.closed) path.close()
                    if (pv.fill != 0) { fillP.color = pv.fill; fillP.alpha = 160; c.drawPath(path, fillP) }
                    if (pv.dashed) line.pathEffect = android.graphics.DashPathEffect(floatArrayOf(10f / k, 8f / k), 0f)
                    c.drawPath(path, line)
                    line.pathEffect = null
                }
            }
            c.restore()
            // إطار التحديد (ويا الكاميرا مثل المشهد)
            c.save(); c.concat(camM)
            st.selBox?.let { b ->
                line.color = 0xFF2EA8E6.toInt(); line.alpha = 255; line.strokeWidth = 2f / k
                line.pathEffect = android.graphics.DashPathEffect(floatArrayOf(8f / k, 6f / k), 0f)
                c.drawRect(b[0] + st.dragDx, b[1] + st.dragDy, b[2] + st.dragDx, b[3] + st.dragDy, line)
                line.pathEffect = null
            }
            // الخطافات: تبين ويا أداة الخطاف (الطبقة الحالية) — الأصفر عليه مفتاح بهالإطار
            if (st.mode == Mode.Draw && st.tool == Tool.Hook) runCatching {
                val o = st.project.call("hooks", org.json.JSONObject().put("layer", st.layerId).put("frame", st.frame), touch = false) as? org.json.JSONObject
                val a = o?.optJSONArray("hooks")
                if (a != null) for (i in 0 until a.length()) {
                    val h = a.getJSONObject(i); val hx = h.getDouble("x").toFloat(); val hy = h.getDouble("y").toFloat(); val r = 9f / k
                    line.color = 0xFF9B2C7A.toInt(); line.alpha = 255; line.strokeWidth = 2f / k
                    fillP.color = if (h.optBoolean("keyed")) 0xFFFFC93C.toInt() else 0xFFFFFFFF.toInt(); fillP.alpha = 255
                    c.drawCircle(hx, hy, r, fillP); c.drawCircle(hx, hy, r, line)
                    c.drawLine(hx - r * 1.6f, hy, hx + r * 1.6f, hy, line); c.drawLine(hx, hy - r * 1.6f, hx, hy + r * 1.6f, line)
                }
            }
            // شبكة الثني
            if (st.latticeEdit) runCatching {
                val o = st.project.call("lattice_points", org.json.JSONObject().put("layer", st.layerId).put("frame", st.frame), touch = false) as? org.json.JSONObject
                if (o != null) {
                    val cols = o.getInt("cols"); val rows = o.getInt("rows"); val a = o.getJSONArray("points")
                    val px = { i: Int -> a.getJSONArray(i).getDouble(0).toFloat() }
                    val py = { i: Int -> a.getJSONArray(i).getDouble(1).toFloat() }
                    line.color = 0xFFF43D4E.toInt(); line.alpha = 200; line.strokeWidth = 1.6f / k
                    for (r in 0 until rows) for (cc in 0 until cols) { val i = r * cols + cc
                        if (cc + 1 < cols) c.drawLine(px(i), py(i), px(i + 1), py(i + 1), line)
                        if (r + 1 < rows) c.drawLine(px(i), py(i), px(i + cols), py(i + cols), line) }
                    fillP.color = if (o.optBoolean("keyed")) 0xFFFFC93C.toInt() else 0xFFFFFFFF.toInt(); fillP.alpha = 255
                    for (i in 0 until a.length()) { c.drawCircle(px(i), py(i), 7f / k, fillP); c.drawCircle(px(i), py(i), 7f / k, line) }
                }
            }
            if (st.lab != null) runCatching { LabOverlay.draw(c, st, fillP, line) }
            // العظام
            if ((st.mode != Mode.Draw || st.lab == Lab.Swing) && st.showBones && !st.clean) {
                val bones = st.cachedBones(st.frame)
                BoneOverlay.draw(c, bones, st.selBone, k, st.smartLabels(), fillP, line, labelP, st.eyeBones, st.boneCircles)
            }
            c.restore()
            c.restore()
        }
    }
}

/** معاينة مؤقتة على اللوحة (ضربة جارية، شكل، لاسو). النقاط بإحداثيات المستند. */
data class PreviewStroke(val points: FloatArray, val color: Int, val width: Float, val alpha: Float = 1f,
                         val closed: Boolean = false, val fill: Int = 0, val dashed: Boolean = false)

/** رسم العظام: كل العظام بأربع أوامر رسم بدل خمس أوامر لكل عظمة (شخصية بـ600 عظمة = 3000 أمر بكل لمسة). */
object BoneOverlay {
    private val points = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeCap = Paint.Cap.ROUND }
    private val p = android.graphics.Path()

    private fun corner(b: FloatArray, o: Int, scale: Float, out: FloatArray) {
        val x0 = b[o + 1]; val y0 = b[o + 2]; val x1 = b[o + 3]; val y1 = b[o + 4]
        val len = hypot(x1 - x0, y1 - y0).coerceAtLeast(1f)
        val nx = -(y1 - y0) / len; val ny = (x1 - x0) / len
        val w = (len * 0.12f).coerceIn(4f / scale, 18f / scale)
        val mx = x0 + (x1 - x0) * 0.2f; val my = y0 + (y1 - y0) * 0.2f
        out[0] = x0; out[1] = y0; out[2] = mx + nx * w; out[3] = my + ny * w; out[4] = x1; out[5] = y1; out[6] = mx - nx * w; out[7] = my - ny * w
    }

    fun draw(c: android.graphics.Canvas, all: FloatArray, sel: Long?, scale: Float, labels: Map<Long, String>, fillP: Paint, line: Paint, labelP: Paint, eyes: Set<Long> = emptySet(), circles: Boolean = false) {
        // أهداف العيون ترسم بشكل عينين، مو عظمة
        var bones = all
        if (eyes.isNotEmpty() && all.isNotEmpty()) {
            val rest = FloatArray(all.size); var m = 0
            for (k in 0 until all[0].toInt()) { val o = 1 + k * 8
                if (all[o].toLong() in eyes) eyeControl(c, all[o + 1], all[o + 2], scale, all[o].toLong() == sel, fillP, line)
                else { all.copyInto(rest, 1 + m * 8, o, o + 8); m++ } }
            rest[0] = m.toFloat(); bones = rest
        }
        val n = if (bones.isEmpty()) 0 else bones[0].toInt()
        if (n == 0) return
        if (circles) {
            // دائرة على كل عظمة (بثلثين طولها): تنسحب مثل العظمة نفسها
            for (k in 0 until n) {
                val o = 1 + k * 8; val on = bones[o].toLong() == sel
                val x = bones[o + 1] + (bones[o + 3] - bones[o + 1]) * 0.62f; val y = bones[o + 2] + (bones[o + 4] - bones[o + 2]) * 0.62f
                val col = (((bones[o + 5].toInt() shl 16) or (bones[o + 6].toInt() and 0xFFFF)) and 0xFFFFFF) or (0xFF shl 24)
                fillP.color = if (on) 0xFFFFC93C.toInt() else 0xFFFFFFFF.toInt(); fillP.alpha = if (on) 235 else 150
                c.drawCircle(x, y, 11f / scale, fillP)
                line.color = col; line.alpha = 255; line.strokeWidth = 2.6f / scale; c.drawCircle(x, y, 11f / scale, line)
                fillP.color = col; fillP.alpha = 255; c.drawCircle(x, y, 3f / scale, fillP)
            }
            return
        }
        val q = FloatArray(8)
        val lines = FloatArray(n * 16)
        val byColor = LinkedHashMap<Int, ArrayList<Int>>()
        var picked = -1
        for (k in 0 until n) {
            val o = 1 + k * 8
            if (bones[o].toLong() == sel) picked = o
            byColor.getOrPut((bones[o + 5].toInt() shl 16) or (bones[o + 6].toInt() and 0xFFFF)) { ArrayList() }.add(o)
            corner(bones, o, scale, q)
            for (e in 0 until 4) { val a = e * 2; val b = (e + 1) % 4 * 2; val i = k * 16 + e * 4; lines[i] = q[a]; lines[i + 1] = q[a + 1]; lines[i + 2] = q[b]; lines[i + 3] = q[b + 1] }
        }
        // التعبئة: مثلثات بأمر واحد (أندرويد 10 وفوق على كرت الشاشة)، والأقدم مسار لكل لون
        if (android.os.Build.VERSION.SDK_INT >= 29 && n > 40) {
            val v = FloatArray(n * 12); val cols = IntArray(n * 6)
            for (k in 0 until n) {
                val o = 1 + k * 8; corner(bones, o, scale, q)
                val i = k * 12
                for (j in 0 until 6) v[i + j] = q[j]
                v[i + 6] = q[0]; v[i + 7] = q[1]; v[i + 8] = q[4]; v[i + 9] = q[5]; v[i + 10] = q[6]; v[i + 11] = q[7]
                val col = (((bones[o + 5].toInt() shl 16) or (bones[o + 6].toInt() and 0xFFFF)) and 0xFFFFFF) or (70 shl 24)
                for (j in 0 until 6) cols[k * 6 + j] = col
            }
            fillP.color = -1; fillP.alpha = 255
            c.drawVertices(android.graphics.Canvas.VertexMode.TRIANGLES, v.size, v, 0, null, 0, cols, 0, null, 0, 0, fillP)
        } else byColor.forEach { (col, os) ->
            p.rewind(); p.fillType = android.graphics.Path.FillType.WINDING
            os.forEach { o -> corner(bones, o, scale, q); p.moveTo(q[0], q[1]); p.lineTo(q[2], q[3]); p.lineTo(q[4], q[5]); p.lineTo(q[6], q[7]); p.close() }
            fillP.color = col; fillP.alpha = 70; c.drawPath(p, fillP)
        }
        // حدود رفيعة بلون العظمة (مثل موهو): الرسمة تبقى واضحة جوّاها
        line.strokeWidth = 1.6f / scale
        byColor.forEach { (col, os) ->
            val xy = FloatArray(os.size * 16); os.forEachIndexed { i, o -> lines.copyInto(xy, i * 16, (o - 1) * 2, (o - 1) * 2 + 16) }
            line.color = col; line.alpha = 255; c.drawLines(xy, line)
        }
        // المفاصل: حلقة بلون العظمة وجواها أبيض
        byColor.forEach { (col, os) ->
            val xy = FloatArray(os.size * 2); os.forEachIndexed { i, o -> xy[i * 2] = bones[o + 1]; xy[i * 2 + 1] = bones[o + 2] }
            points.color = col; points.strokeWidth = 11.6f / scale; c.drawPoints(xy, points)
            points.color = 0xFFFFFFFF.toInt(); points.strokeWidth = 8.4f / scale; c.drawPoints(xy, points)
        }
        if (picked >= 0) {
            corner(bones, picked, scale, q)
            p.rewind(); p.moveTo(q[0], q[1]); p.lineTo(q[2], q[3]); p.lineTo(q[4], q[5]); p.lineTo(q[6], q[7]); p.close()
            fillP.color = 0xFFFFC93C.toInt(); fillP.alpha = 230; c.drawPath(p, fillP)
            line.color = 0xFF5B124F.toInt(); line.alpha = 255; c.drawPath(p, line)
            fillP.color = 0xFFFFFFFF.toInt(); fillP.alpha = 255; c.drawCircle(q[0], q[1], 5f / scale, fillP); c.drawCircle(q[0], q[1], 5f / scale, line)
        }
        // اسم عظمة التحكم جنبها مثل موهو
        // الأسماء الي تركب فوق بعض ما تنكتب: العظمة المختارة أول، وكل ما تكبّر اللوحة تطلع أسماء أكثر
        if (labels.isNotEmpty()) {
            labelP.textSize = 13f / scale; labelN = 0
            if (picked >= 0) label(c, bones, picked, scale, true, labels, labelP)
            for (k in 0 until n) { val o = 1 + k * 8; if (o != picked) label(c, bones, o, scale, false, labels, labelP) }
        }
    }

    /** تحكم العيون: عينين صغار بكل وحدة ⊕ وجوّاهن مقبض، تنسحب سوه والعيون تتابع. */
    private fun eyeControl(c: android.graphics.Canvas, x: Float, y: Float, scale: Float, on: Boolean, fillP: Paint, line: Paint) {
        val rx = 15f / scale; val ry = 12f / scale
        val ink = if (on) 0xFF5B124F.toInt() else 0xFF0E8C99.toInt()
        line.strokeWidth = 2f / scale
        for (side in intArrayOf(-1, 1)) {
            val cx = x + side * (rx + 3f / scale)
            fillP.color = if (on) 0xFFFFE9A8.toInt() else 0xFFFFFFFF.toInt(); fillP.alpha = 235
            c.drawOval(cx - rx, y - ry, cx + rx, y + ry, fillP)
            line.color = ink; line.alpha = 255; c.drawOval(cx - rx, y - ry, cx + rx, y + ry, line)
            val r = 6f / scale
            c.drawCircle(cx, y, r, line); c.drawLine(cx - r * 1.5f, y, cx + r * 1.5f, y, line); c.drawLine(cx, y - r * 1.5f, cx, y + r * 1.5f, line)
        }
        val h = y + ry + 7f / scale; val w = rx * 2f
        p.rewind(); p.moveTo(x - w, h); p.lineTo(x - w * 0.6f, h - 4f / scale); p.lineTo(x + w, h); p.lineTo(x - w * 0.6f, h + 4f / scale); p.close()
        fillP.color = ink; fillP.alpha = 90; c.drawPath(p, fillP); c.drawPath(p, line)
    }

    private var labelBox = FloatArray(256); private var labelN = 0
    private val labelW = HashMap<String, Float>()
    private fun label(c: android.graphics.Canvas, bones: FloatArray, o: Int, scale: Float, on: Boolean, labels: Map<Long, String>, labelP: Paint) {
        val name = com.risha.studio.ui.ArNames.ar(labels[bones[o].toLong()] ?: return)
        val w = labelW.getOrPut(name) { labelP.measureText(name) * scale } / scale
        val x = bones[o + 3] + 4f / scale; val y = bones[o + 4] - 4f / scale; val h = 15f / scale
        for (i in 0 until labelN) { val j = i * 3; if (kotlin.math.abs(labelBox[j + 1] - y) < h && x < labelBox[j + 2] && labelBox[j] < x + w) return }
        if (labelN * 3 + 3 > labelBox.size) labelBox = labelBox.copyOf(labelBox.size * 2)
        labelBox[labelN * 3] = x; labelBox[labelN * 3 + 1] = y; labelBox[labelN * 3 + 2] = x + w; labelN++
        labelP.color = if (on) 0xFFFFC93C.toInt() else 0xFF16B8C8.toInt()
        c.drawText(name, x, y, labelP)
    }
}
