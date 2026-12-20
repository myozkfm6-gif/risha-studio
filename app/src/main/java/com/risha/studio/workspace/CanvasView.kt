package com.risha.studio.workspace

import android.graphics.Paint
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.nativeCanvas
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
data class View(val ox: Float = 0f, val oy: Float = 0f, val scale: Float = 1f, val rot: Float = 0f) {
    fun toDoc(x: Float, y: Float): Pair<Float, Float> {
        val dx = (x - ox) / scale; val dy = (y - oy) / scale
        val c = cos(-rot); val s = sin(-rot)
        return (dx * c - dy * s) to (dx * s + dy * c)
    }
    fun toScreen(x: Float, y: Float): Pair<Float, Float> {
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
}

private val rendererTL = ThreadLocal.withInitial { Renderer() }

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
    Canvas(modifier.fillMaxSize().pointerInput(st.palmReject) {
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
                while (true) {
                    ev = awaitPointerEvent()
                    val pressed = ev.changes.filter { it.pressed }
                    if (pressed.isEmpty()) { if (drawing) input.up(); break }
                    if (pressed.size >= 2 && !multi) {
                        // إصبع ثاني: إلغاء الضربة الجارية والتحول للعرض
                        if (drawing) input.cancel(); drawing = false; multi = true
                        gesture()?.let { lastC = it.first; lastD = it.second; lastA = it.third }
                        continue
                    }
                    if (multi) {
                        val g = gesture() ?: continue
                        val (c, d, a) = g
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
                        ch.historical.forEach { h -> input.move(h.position.x, h.position.y, if (stylus) first.pressure else 1f) }
                        if (ch.positionChanged()) input.move(ch.position.x, ch.position.y, if (stylus) ch.pressure.coerceIn(0.05f, 1f) else 1f)
                        ch.consume()
                    }
                    if (ev.type == PointerEventType.Release && pressed.isEmpty()) break
                }
            }
        }
    }) {
        @Suppress("UNUSED_EXPRESSION") st.tick // يعيد الرسم عند كل تغيير
        val s = st.project.summary
        drawIntoCanvas { cc ->
            val c = cc.nativeCanvas
            c.save()
            c.translate(st.view.ox, st.view.oy)
            c.rotate(Math.toDegrees(st.view.rot.toDouble()).toFloat())
            c.scale(st.view.scale, st.view.scale)
            c.drawRect(6f / st.view.scale, 8f / st.view.scale, s.width + 6f / st.view.scale, s.height + 8f / st.view.scale, shadow)
            bg.color = s.background
            c.drawRect(0f, 0f, s.width.toFloat(), s.height.toFloat(), bg)
            c.save(); c.clipRect(0f, 0f, s.width.toFloat(), s.height.toFloat())
            val fr = st.frame.toFloat()
            if (st.onion && !st.playing) {
                if (st.frame > 0) renderer.draw(c, st.project.drawList((fr - 1)), st.project::bitmap, 0xFFF43D4E.toInt(), 0.28f)
                if (st.frame < s.frames - 1) renderer.draw(c, st.project.drawList(fr + 1), st.project::bitmap, 0xFF2EA8E6.toInt(), 0.28f)
            }
            renderer.draw(c, st.project.drawList(fr), st.project::bitmap)
            c.restore()
            // معاينة الضربة الجارية
            st.preview?.let { pv ->
                line.color = pv.color; line.alpha = (pv.alpha * 255).toInt(); line.strokeWidth = pv.width
                if (pv.points.size >= 2) {
                    val path = android.graphics.Path()
                    path.moveTo(pv.points[0], pv.points[1])
                    var i = 2
                    while (i + 1 < pv.points.size) { path.lineTo(pv.points[i], pv.points[i + 1]); i += 2 }
                    if (pv.closed) path.close()
                    if (pv.fill != 0) { fillP.color = pv.fill; fillP.alpha = 160; c.drawPath(path, fillP) }
                    if (pv.dashed) line.pathEffect = android.graphics.DashPathEffect(floatArrayOf(10f / st.view.scale, 8f / st.view.scale), 0f)
                    c.drawPath(path, line)
                    line.pathEffect = null
                }
            }
            // إطار التحديد
            st.selBox?.let { b ->
                line.color = 0xFF2EA8E6.toInt(); line.alpha = 255; line.strokeWidth = 2f / st.view.scale
                line.pathEffect = android.graphics.DashPathEffect(floatArrayOf(8f / st.view.scale, 6f / st.view.scale), 0f)
                c.drawRect(b[0] + st.dragDx, b[1] + st.dragDy, b[2] + st.dragDx, b[3] + st.dragDy, line)
                line.pathEffect = null
            }
            // العظام
            if (st.mode != Mode.Draw) {
                val bones = st.project.bones(fr)
                val n = if (bones.isEmpty()) 0 else bones[0].toInt()
                for (k in 0 until n) {
                    val o = 1 + k * 8
                    val id = bones[o].toLong()
                    val x0 = bones[o + 1]; val y0 = bones[o + 2]; val x1 = bones[o + 3]; val y1 = bones[o + 4]
                    val col = (bones[o + 5].toInt() shl 16) or (bones[o + 6].toInt() and 0xFFFF)
                    val sel = id == st.selBone
                    val len = hypot(x1 - x0, y1 - y0).coerceAtLeast(1f)
                    val nx = -(y1 - y0) / len; val ny = (x1 - x0) / len
                    val w = (len * 0.12f).coerceIn(4f / st.view.scale, 18f / st.view.scale)
                    val p = android.graphics.Path().apply {
                        moveTo(x0, y0); lineTo(x0 + (x1 - x0) * 0.2f + nx * w, y0 + (y1 - y0) * 0.2f + ny * w)
                        lineTo(x1, y1); lineTo(x0 + (x1 - x0) * 0.2f - nx * w, y0 + (y1 - y0) * 0.2f - ny * w); close()
                    }
                    fillP.color = if (sel) 0xFFFFC93C.toInt() else col; fillP.alpha = if (sel) 230 else 170
                    c.drawPath(p, fillP)
                    line.color = if (sel) 0xFF5B124F.toInt() else 0xFFFFFFFF.toInt(); line.alpha = 255; line.strokeWidth = 1.6f / st.view.scale
                    c.drawPath(p, line)
                    fillP.color = 0xFFFFFFFF.toInt(); fillP.alpha = 255
                    c.drawCircle(x0, y0, 5f / st.view.scale, fillP)
                    line.color = col; c.drawCircle(x0, y0, 5f / st.view.scale, line)
                }
            }
            c.restore()
        }
    }
}

/** معاينة مؤقتة على اللوحة (ضربة جارية، شكل، لاسو). النقاط بإحداثيات المستند. */
data class PreviewStroke(val points: FloatArray, val color: Int, val width: Float, val alpha: Float = 1f,
                         val closed: Boolean = false, val fill: Int = 0, val dashed: Boolean = false)
