package com.risha.studio.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.risha.studio.export.Platform

/** أيقونة كل منصة مرسومة بالكود (للدلالة على وجهة النشر بس). */
@Composable
fun PlatformIcon(p: Platform, size: Dp = 26.dp) = Canvas(Modifier.size(size)) {
    val s = this.size.minDimension / 24f
    fun o(x: Float, y: Float) = Offset(x * s, y * s)
    fun tile(b: Brush, x: Float = 1f, y: Float = 1f, w: Float = 22f, h: Float = 22f, r: Float = 6f) = drawRoundRect(b, o(x, y), Size(w * s, h * s), CornerRadius(r * s))
    fun solid(c: Long) = Brush.linearGradient(listOf(Color(c), Color(c)))
    when (p) {
        Platform.YouTube -> { tile(solid(0xFFFF0000), 1f, 4f, 22f, 16f, 5f); drawPath(Path().apply { moveTo(9.7f * s, 8.4f * s); lineTo(16f * s, 12f * s); lineTo(9.7f * s, 15.6f * s); close() }, Color.White) }
        Platform.TikTok -> { tile(solid(0xFF010101)); note(-0.7f, -0.5f, Color(0xFF25F4EE), s); note(0.7f, 0.5f, Color(0xFFFE2C55), s); note(0f, 0f, Color.White, s) }
        Platform.Instagram -> {
            tile(Brush.linearGradient(listOf(Color(0xFFFEDA75), Color(0xFFFA7E1E), Color(0xFFD62976), Color(0xFF962FBF), Color(0xFF4F5BD5)), o(2f, 23f), o(22f, 1f)))
            drawRoundRect(Color.White, o(5.5f, 5.5f), Size(13f * s, 13f * s), CornerRadius(4f * s), Stroke(1.8f * s)); drawCircle(Color.White, 3.1f * s, o(12f, 12f), style = Stroke(1.8f * s)); drawCircle(Color.White, 0.9f * s, o(15.7f, 8.3f))
        }
        Platform.Facebook -> { drawCircle(Color(0xFF1877F2), 11f * s, o(12f, 12f))
            drawPath(Path().apply { moveTo(16f * s, 7.2f * s); lineTo(14.6f * s, 7.2f * s); cubicTo(13.2f * s, 7.2f * s, 13f * s, 8f * s, 13f * s, 9f * s); lineTo(13f * s, 22.6f * s) }, Color.White, style = Stroke(2.9f * s))
            drawLine(Color.White, o(9.4f, 13f), o(16f, 13f), 2.7f * s) }
        Platform.X -> { tile(solid(0xFF000000)); drawLine(Color.White, o(17.2f, 6.2f), o(6.8f, 17.8f), 1.7f * s)
            drawPath(Path().apply { moveTo(6.4f * s, 6.2f * s); lineTo(9.4f * s, 6.2f * s); lineTo(17.6f * s, 17.8f * s); lineTo(14.6f * s, 17.8f * s); close() }, Color.Black)
            drawPath(Path().apply { moveTo(6.4f * s, 6.2f * s); lineTo(9.4f * s, 6.2f * s); lineTo(17.6f * s, 17.8f * s); lineTo(14.6f * s, 17.8f * s); close() }, Color.White, style = Stroke(1.4f * s)) }
    }
}

private fun DrawScope.note(dx: Float, dy: Float, c: Color, s: Float) {
    fun o(x: Float, y: Float) = Offset((x + dx) * s, (y + dy) * s)
    val w = 2.4f * s
    drawCircle(c, 3f * s, o(9.7f, 14.8f), style = Stroke(w))
    drawLine(c, o(12.8f, 14.8f), o(12.8f, 5.4f), w, StrokeCap.Butt)
    drawPath(Path().apply { val a = o(12.8f, 5.4f); moveTo(a.x, a.y); val e = o(17.4f, 9.6f); cubicTo(o(13f, 8f).x, o(13f, 8f).y, o(15f, 9.6f).x, o(15f, 9.6f).y, e.x, e.y) }, c, style = Stroke(w))
}
