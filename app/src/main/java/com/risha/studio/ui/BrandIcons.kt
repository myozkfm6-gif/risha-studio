package com.risha.studio.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** أيقونات الشاشات الخارجية: ممتلئة بلونين (اللون الأساسي + طبقة خفيفة منه) على شبكة 24×24. */
enum class Glyph { Home, Examples, Store, Video, Learn, Brush, Character, Frames, Import }

@Composable
fun GlyphIcon(g: Glyph, color: Color, size: Dp = 24.dp, modifier: Modifier = Modifier) = Canvas(modifier.size(size)) {
    val s = this.size.minDimension / 24f
    val soft = color.copy(alpha = color.alpha * 0.38f)
    fun o(x: Float, y: Float) = Offset(x * s, y * s)
    fun box(x: Float, y: Float, w: Float, h: Float, r: Float, c: Color = color) = drawRoundRect(c, o(x, y), Size(w * s, h * s), CornerRadius(r * s))
    fun dot(x: Float, y: Float, r: Float, c: Color = color) = drawCircle(c, r * s, o(x, y))
    fun line(x0: Float, y0: Float, x1: Float, y1: Float, w: Float = 2.4f, c: Color = color) = drawLine(c, o(x0, y0), o(x1, y1), w * s, StrokeCap.Round)
    fun shape(c: Color = color, b: Path.() -> Unit) {
        val p = Path().apply(b).apply { transform(androidx.compose.ui.graphics.Matrix().apply { scale(s, s) }) }
        drawPath(p, c)
        drawPath(p, c, style = Stroke(1.2f * s, cap = StrokeCap.Round, join = StrokeJoin.Round))
    }
    when (g) {
        Glyph.Home -> {
            shape(soft) { moveTo(5f, 11f); lineTo(12f, 5f); lineTo(19f, 11f); lineTo(19f, 20f); lineTo(5f, 20f); close() }
            line(3f, 11.5f, 12f, 4f); line(12f, 4f, 21f, 11.5f)
            box(9.5f, 13f, 5f, 7.5f, 2f)
        }
        Glyph.Examples -> { box(8f, 3f, 13f, 13f, 4f, soft); box(3f, 8f, 13f, 13f, 4f); dot(9.5f, 14.5f, 2.6f, soft) }
        Glyph.Store -> {
            box(5f, 11f, 14f, 10f, 2.5f, soft)
            shape { moveTo(4f, 4f); lineTo(20f, 4f); lineTo(21.5f, 9.5f); cubicTo(20.5f, 12.5f, 16.5f, 12.5f, 15.5f, 10f); cubicTo(14f, 12.5f, 10f, 12.5f, 8.5f, 10f); cubicTo(7.5f, 12.5f, 3.5f, 12.5f, 2.5f, 9.5f); close() }
            box(9.5f, 15f, 5f, 6f, 1.8f)
        }
        Glyph.Video -> {
            box(2.5f, 5f, 19f, 14f, 5f, soft)
            shape { moveTo(10f, 9f); lineTo(16f, 12f); lineTo(10f, 15f); close() }
        }
        Glyph.Learn -> {
            shape(soft) { moveTo(6f, 11f); lineTo(6f, 16.5f); cubicTo(8f, 20f, 16f, 20f, 18f, 16.5f); lineTo(18f, 11f); lineTo(12f, 14f); close() }
            shape { moveTo(12f, 4f); lineTo(22f, 9f); lineTo(12f, 13.5f); lineTo(2f, 9f); close() }
            line(21.5f, 9.5f, 21.5f, 15f, 1.6f)
        }
        Glyph.Brush -> {
            line(20f, 4f, 11f, 13f, 3.4f)
            shape { moveTo(9f, 12.5f); cubicTo(5f, 12.5f, 6f, 18f, 3f, 20f); cubicTo(8f, 22f, 12.5f, 19f, 11.5f, 15f); close() }
            dot(17f, 18f, 3f, soft)
        }
        Glyph.Character -> {
            dot(12f, 6.5f, 4f)
            shape(soft) { moveTo(5f, 21f); cubicTo(5f, 10f, 19f, 10f, 19f, 21f); close() }
            line(9f, 20f, 15f, 15f, 2f); dot(9f, 20f, 2f); dot(15f, 15f, 2f)
        }
        Glyph.Frames -> {
            box(2.5f, 6f, 5f, 12f, 2f, soft); box(16.5f, 6f, 5f, 12f, 2f, soft)
            box(8.5f, 4f, 7f, 16f, 2.5f)
        }
        Glyph.Import -> {
            box(3f, 12f, 18f, 9f, 3.5f, soft)
            line(12f, 3f, 12f, 14f, 2.8f); line(7.5f, 10f, 12f, 14.5f, 2.8f); line(16.5f, 10f, 12f, 14.5f, 2.8f)
        }
    }
}
