package com.risha.studio.production

import android.graphics.Paint
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.risha.studio.export.AudioClip
import com.risha.studio.export.AudioEdit
import com.risha.studio.ui.tr
import com.risha.studio.workspace.WorkState
import kotlin.math.abs

private val ROLE_COLOR = mapOf("music" to Color(0xFF6F5AA8), "sfx" to Color(0xFFA97A33))
private val VOICE = Color(0xFF2E8070)

/** مسار على الخط الزمني: (الشخصية، الدور). */
internal fun lanesOf(clips: List<AudioClip>): List<Pair<String, String>> =
    clips.map { it.owner to it.role.ifBlank { "voice" } }.distinct().sortedWith(compareBy({ it.second != "voice" }, { it.first }, { it.second }))

internal fun timeText(frame: Float, fps: Int): String {
    val t = (frame / fps.coerceAtLeast(1)).toInt()
    return "%02d:%02d".format(t / 60, t % 60)
}

/**
 * الخط الزمني بشريطين: شريط الوقت فوق، وشريط الإطارات تحته، وبعدها مسارات الصوت.
 * سحب على الوقت/الإطارات = تنقّل. سحب مقطع = نقله، وسحب طرفه = قصّه. سحب الفراغ = تمرير.
 */
@Composable
fun ProductionTimeline(st: WorkState, ps: ProductionState, modifier: Modifier = Modifier) {
    val s = st.project.summary
    val fps = s.fps.coerceAtLeast(1)
    val dens = LocalDensity.current
    val unit = with(dens) { 1.dp.toPx() }
    val rulerH = 18 * unit; val framesH = 26 * unit; val laneH = 30 * unit; val labelW = 76 * unit
    val clips = ps.clips
    val lanes = lanesOf(ps.drag ?: clips)
    val keyed = remember(st.tick, ps.rig?.root) { ps.keyedFrames(st) }
    val text = remember { Paint(Paint.ANTI_ALIAS_FLAG) }
    val latest = rememberUpdatedState(clips)

    Canvas(modifier.fillMaxWidth().semantics { contentDescription = tr("الخط الزمني للإنتاج") }.pointerInput(fps, s.frames) {
        awaitEachGesture {
            val down = awaitFirstDown()
            val px = ps.pxFrame * unit
            fun frameAt(x: Float) = (x - labelW + ps.scroll) / px
            val p = down.position
            val list = latest.value
            val order = lanesOf(list)
            val lane = ((p.y - rulerH - framesH) / laneH).let { if (it < 0) -1 else it.toInt() }
            val hit = if (p.x < labelW || lane !in order.indices) null else list.lastOrNull { c ->
                c.owner to c.role.ifBlank { "voice" } == order[lane] && frameAt(p.x) >= c.start - 6 * unit / px && frameAt(p.x) <= c.start + ps.length(c, fps) + 6 * unit / px
            }
            fun scrub(x: Float) { st.playing = false; st.frame = frameAt(x).toInt().coerceIn(0, s.frames - 1) }
            val edge = 12 * unit / px
            val mode = when {
                hit != null -> {
                    ps.clipId = hit.id
                    val f = frameAt(p.x)
                    if (f - hit.start < minOf(edge, ps.length(hit, fps) / 3)) 1 else if (hit.start + ps.length(hit, fps) - f < minOf(edge, ps.length(hit, fps) / 3)) 2 else 3
                }
                p.y < rulerH + framesH && p.x >= labelW -> { scrub(p.x); 0 }
                else -> 4
            }
            var moved = 0f
            while (true) {
                val ev = awaitPointerEvent()
                val ch = ev.changes.firstOrNull { it.id == down.id } ?: break
                if (!ch.pressed) break
                val d = ch.positionChange(); moved += d.x
                ch.consume()
                if (mode == 0) scrub(ch.position.x)
                else if (mode == 4) ps.scroll = (ps.scroll - d.x).coerceIn(0f, maxOf(0f, (s.frames + fps) * px - (size.width - labelW)))
                else if (hit != null && abs(moved) > 3 * unit) {
                    val delta = moved / px
                    val src = ps.seconds(hit.asset)
                    ps.drag = when (mode) {
                        1 -> AudioEdit.trimStart(list, hit.id, ps.snap(st, hit.start + delta), fps, src)
                        2 -> AudioEdit.trimEnd(list, hit.id, ps.snap(st, hit.start + ps.length(hit, fps) + delta), fps, src)
                        else -> AudioEdit.move(list, hit.id, ps.snap(st, hit.start + delta))
                    }
                }
            }
            ps.drag?.let { ps.setClips(st, it) }
            ps.drag = null
        }
    }) {
        val px = ps.pxFrame * unit
        val scroll = ps.scroll
        fun x(frame: Float) = labelW + frame * px - scroll
        val from = (scroll / px).toInt().coerceAtLeast(0)
        val to = ((scroll + size.width) / px).toInt() + 1
        drawRect(Color(0xFF141A21))
        drawRect(Color(0xFF1C242D), Offset(labelW, rulerH), Size(size.width - labelW, framesH))
        val canvas: (android.graphics.Canvas.() -> Unit) -> Unit = { block -> drawIntoCanvas { it.nativeCanvas.block() } }
        // شريط الوقت: كل ثانية أو أكثر حسب التكبير
        val step = generateSequence(1) { it * 2 }.first { it * fps * px >= 46 * unit }
        var sec = (from / fps) / step * step
        while (sec * fps <= to) {
            val at = x((sec * fps).toFloat())
            if (at >= labelW) canvas { text.color = 0xFFB9BDD0.toInt(); text.textSize = 10 * unit; text.textAlign = Paint.Align.CENTER; drawText(timeText((sec * fps).toFloat(), fps), at, 13 * unit, text) }
            val half = x((sec + step / 2f) * fps)
            if (half >= labelW) drawCircle(Color(0xFF6A6F85), 1.6f * unit, Offset(half, 9 * unit))
            sec += step
        }
        // شريط الإطارات: خانة لكل إطار، والمفاتيح معلّمة
        val every = generateSequence(1) { if (it == 1) 5 else it * 2 }.first { it * px >= 24 * unit }
        for (f in from..minOf(to, s.frames - 1)) {
            val at = x(f.toFloat())
            if (at + px < labelW) continue
            if (px >= 5 * unit) drawRect(if (f % 2 == 0) Color(0xFF222B35) else Color(0xFF2B3541), Offset(maxOf(at, labelW), rulerH + 2 * unit), Size(px - unit, framesH - 4 * unit))
            if (f in keyed) drawCircle(Color(0xFFFFC93C), minOf(3.5f * unit, maxOf(px / 2f, 1.5f * unit)), Offset(at + px / 2, rulerH + framesH - 8 * unit))
            if ((f % every == 0 || f == st.frame) && at >= labelW) canvas { text.color = if (f == st.frame) 0xFFFFFFFF.toInt() else 0xFF8F95AD.toInt(); text.textSize = 9 * unit; text.textAlign = Paint.Align.LEFT; drawText("${f + 1}", at + unit, rulerH + 12 * unit, text) }
        }
        // مسارات الصوت
        val shown = ps.drag ?: clips
        lanes.forEachIndexed { i, lane ->
            val top = rulerH + framesH + i * laneH
            for (c in shown) if (c.owner to c.role.ifBlank { "voice" } == lane) {
                val a = x(c.start); val w = ps.length(c, fps) * px
                if (a + w < labelW || a > size.width) continue
                val color = ROLE_COLOR[lane.second] ?: VOICE
                drawRect(color.copy(alpha = if (c.muted) 0.25f else 0.55f), Offset(a, top + 3 * unit), Size(maxOf(w, 2f), laneH - 6 * unit))
                // الموجة من نفس الجزء المقصوص
                val wave = ps.wave(c.asset)
                if (wave != null && w > 4) {
                    var px0 = maxOf(a, labelW)
                    val gap = 2.5f * unit
                    while (px0 < minOf(a + w, size.width)) {
                        val sec0 = c.trim + (px0 - a) / px / fps * c.speed
                        val v = wave.getOrElse((sec0 * ProductionState.WAVE_HZ).toInt()) { 0f } * c.volume.coerceAtMost(1.5f)
                        val h = maxOf(unit, v * (laneH - 10 * unit) / 2)
                        drawLine(Color.White.copy(alpha = 0.85f), Offset(px0, top + laneH / 2 - h), Offset(px0, top + laneH / 2 + h), 1.4f * unit)
                        px0 += gap
                    }
                }
                if (c.id == ps.clipId) {
                    drawRect(Color.White, Offset(a, top + 3 * unit), Size(w, 2 * unit)); drawRect(Color.White, Offset(a, top + laneH - 5 * unit), Size(w, 2 * unit))
                    drawRect(Color.White, Offset(a, top + 3 * unit), Size(5 * unit, laneH - 6 * unit)); drawRect(Color.White, Offset(a + w - 5 * unit, top + 3 * unit), Size(5 * unit, laneH - 6 * unit))
                }
                if (w > 40 * unit) canvas { text.color = 0xFFFFFFFF.toInt(); text.textSize = 9 * unit; text.textAlign = Paint.Align.LEFT
                    save(); clipRect(maxOf(a, labelW), top, a + w, top + laneH); drawText(c.name, maxOf(a, labelW) + 7 * unit, top + 13 * unit, text); restore() }
            }
            drawRect(Color(0xFF141A21), Offset(0f, top), Size(labelW, laneH))
            canvas { text.color = 0xFFD7DAE8.toInt(); text.textSize = 10 * unit; text.textAlign = Paint.Align.LEFT
                val name = lane.first.ifBlank { tr(if (lane.second == "music") "موسيقى" else if (lane.second == "sfx") "مؤثرات" else "صوت") }
                save(); clipRect(0f, top, labelW - 2 * unit, top + laneH); drawText(name, 6 * unit, top + laneH / 2 + 4 * unit, text); restore() }
        }
        // رأس التشغيل
        val head = x(st.frame + 0f)
        if (head >= labelW) { drawLine(Color(0xFFF0594F), Offset(head, 0f), Offset(head, size.height), 2 * unit); drawCircle(Color(0xFFF0594F), 5 * unit, Offset(head, 5 * unit)) }
    }
    // أثناء التشغيل الخط يمشي ويا الرأس
    LaunchedEffect(st.frame, ps.width, ps.pxFrame) {
        if (!st.playing || ps.width <= 0) return@LaunchedEffect
        val px = ps.pxFrame * unit; val view = ps.width - labelW
        val at = st.frame * px - ps.scroll
        if (at < 0 || at > view * 0.85f) ps.scroll = maxOf(0f, st.frame * px - view * 0.15f)
    }
}
